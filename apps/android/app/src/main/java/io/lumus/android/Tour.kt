package io.lumus.android

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.ui.graphics.graphicsLayer
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** The step-by-step tour of the desktop's guide.rs: a dimmed screen with one highlighted area and a caption. */
enum class TourSpot {
    TAB_TODAY, TAB_DEADLINES, TAB_SUBJECTS, TAB_EXAMS, TAB_NEWS,
    BELL, GEAR,
    PROFILE, COURSES, GOOGLE, PORTAL, ALERTS,
}

class TourStep(val spot: TourSpot, val settings: Boolean, val title: String, val text: String)

val TOUR = listOf(
    TourStep(TourSpot.TAB_TODAY, false, "Hôm nay", "Xem nhanh việc cần làm trong ngày, buổi học sắp tới, thay đổi lịch và thông báo mới."),
    TourStep(TourSpot.TAB_DEADLINES, false, "Deadline", "Theo dõi bài tập theo ngày hoặc môn, thêm việc cá nhân và nộp bài ngay trong ứng dụng."),
    TourStep(TourSpot.TAB_SUBJECTS, false, "Môn học", "Xem giảng viên, chương trình đào tạo và tải tài liệu từng môn để mở ngoại tuyến."),
    TourStep(TourSpot.TAB_EXAMS, false, "Lịch thi", "Xem ca thi tự khớp theo môn và lớp, chọn lại ca thi hoặc mở kế hoạch năm học."),
    TourStep(TourSpot.TAB_NEWS, false, "Tin trường", "Đọc thông báo đã lọc theo khoa, chương trình và khoá học; tạo lời nhắc từ hạn trong tin và PDF."),
    TourStep(TourSpot.BELL, false, "Hộp thông báo", "Mọi lời nhắc Lumus đã gửi nằm ở chuông. Chạm một tin để đọc, ghim hoặc xoá."),
    TourStep(TourSpot.GEAR, false, "Cài đặt", "Mở Cài đặt để chọn hồ sơ học tập, kết nối tài khoản và tuỳ chỉnh thông báo."),
    TourStep(TourSpot.PROFILE, true, "Hồ sơ học tập", "Chọn khoa, ngành và chương trình học để Lumus lấy đúng trang Courses, lịch thi và nguồn tin."),
    TourStep(TourSpot.COURSES, true, "Kết nối Courses", "Đăng nhập trang Courses bạn học để đồng bộ bài tập, môn học và tin diễn đàn."),
    TourStep(TourSpot.GOOGLE, true, "Google Calendar", "Mở Mục đồng bộ, bật ít nhất một mục rồi chạm Kết nối nếu muốn dùng Google Calendar."),
    TourStep(TourSpot.PORTAL, true, "Portal & thời khoá biểu", "Mỗi học kỳ lấy thời khoá biểu từ Portal (hoặc mở PDF thời khoá biểu với Chương trình Đề án CNTT)."),
    TourStep(TourSpot.ALERTS, true, "Tuỳ chỉnh thông báo", "Chọn chế độ nhắc, mốc báo trước hạn, giờ yên lặng và tự động cập nhật thay đổi lịch."),
)

/**
 * The highlight for an element's [bounds]: a circle around a small icon button, otherwise a rounded
 * box with [pad] around it, always kept on screen and above the navigation bar ([bottom]).
 */
fun spotlight(bounds: Rect, width: Float, bottom: Float, pad: Float, small: Float): Pair<Rect, Boolean> {
    if (bounds.width <= small && bounds.height <= small) {
        // Icon buttons have a 48dp touch target around a 24dp icon: a circle just inside that target.
        val radius = minOf(bounds.width, bounds.height) / 2
        val c = Offset(bounds.center.x.coerceIn(radius, width - radius), bounds.center.y.coerceIn(radius, bottom - radius))
        return Rect(c, radius) to true
    }
    val r = bounds.inflate(pad)
    return Rect(maxOf(r.left, pad), maxOf(r.top, pad), minOf(r.right, width - pad), minOf(r.bottom, bottom - pad)) to false
}

/** The step after [from] in direction [dir] (1 or -1) that is not in [missing]; null past either end. */
fun nextTourStep(from: Int, dir: Int, count: Int, missing: Set<Int>): Int? {
    var i = from + dir
    while (i in 0 until count) {
        if (i !in missing) return i
        i += dir
    }
    return null
}

/** Where the tagged elements are on screen right now, and which one the tour wants. */
object TourBounds {
    val rects = mutableStateMapOf<TourSpot, Rect>()
    var current by mutableStateOf<TourSpot?>(null)
}

/** Tags an element so the tour can highlight it; scrolls it into view when it is the current step. */
fun Modifier.tourSpot(spot: TourSpot): Modifier = composed {
    val requester = remember { BringIntoViewRequester() }
    DisposableEffect(spot) { onDispose { TourBounds.rects.remove(spot) } }
    LaunchedEffect(TourBounds.current) { if (TourBounds.current == spot) requester.bringIntoView() }
    bringIntoViewRequester(requester).onGloballyPositioned { TourBounds.rects[spot] = it.boundsInWindow() }
}

@Composable
fun TourOverlay(step: Int, ui: UiState, model: LumusModel) {
    val s = TOUR[step]
    val activeSteps = (0 until TOUR.size).filter { it !in ui.tourMissing }
    val pos = (activeSteps.indexOf(step) + 1).coerceAtLeast(1)
    val total = activeSteps.size.coerceAtLeast(1)
    val hasPrev = nextTourStep(step, -1, TOUR.size, ui.tourMissing) != null
    val hasNext = nextTourStep(step, 1, TOUR.size, ui.tourMissing) != null
    val rect = TourBounds.rects[s.spot]
    val density = LocalDensity.current
    var measuredHeight by remember { mutableFloatStateOf(0f) }
    val fallbackHeight = with(density) { LocalConfiguration.current.screenHeightDp.dp.toPx() }
    val height = if (measuredHeight > 0f) measuredHeight else fallbackHeight
    val visible = rect?.takeIf { it.bottom > 0 && it.top < height && it.width > 0 }
    LaunchedEffect(step) {
        TourBounds.current = s.spot
        // The page may still be opening or scrolling; an element that never shows up is skipped.
        delay(1200)
        val h = if (measuredHeight > 0f) measuredHeight else fallbackHeight
        if (TourBounds.rects[s.spot]?.let { it.bottom > 0 && it.top < h && it.width > 0 } != true) model.tourMissing(step)
    }
    val reduced = LocalReducedMotion.current
    val dim = Color.Black.copy(alpha = 0.62f)
    val pad = with(density) { 6.dp.toPx() }
    val small = with(density) { 56.dp.toPx() }
    val navBar = WindowInsets.navigationBars.getBottom(density).toFloat()
    val overlayAlpha = remember { Animatable(if (reduced) 1f else 0f) }
    val spotL = remember { Animatable(0f) }
    val spotT = remember { Animatable(0f) }
    val spotR = remember { Animatable(0f) }
    val spotB = remember { Animatable(0f) }
    val spotRadius = remember { Animatable(0f) }
    var spotReady by remember { mutableStateOf(false) }
    var canvasWidth by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(reduced) {
        if (reduced) overlayAlpha.snapTo(1f)
        else overlayAlpha.animateTo(1f, tween(Motion.MediumMs, easing = Motion.EmphasizedDecelerate))
    }
    LaunchedEffect(visible, canvasWidth, height, navBar, reduced) {
        val target = visible ?: return@LaunchedEffect
        if (canvasWidth <= 0f || height <= 0f) return@LaunchedEffect
        val (r, round) = spotlight(target, canvasWidth, height - navBar, pad, small)
        val radius = if (round) r.width / 2f else with(density) { 14.dp.toPx() }
        if (!spotReady || reduced) {
            spotL.snapTo(r.left)
            spotT.snapTo(r.top)
            spotR.snapTo(r.right)
            spotB.snapTo(r.bottom)
            spotRadius.snapTo(radius)
            spotReady = true
        } else {
            coroutineScope {
                launch { spotL.animateTo(r.left, Motion.SpotlightSpring) }
                launch { spotT.animateTo(r.top, Motion.SpotlightSpring) }
                launch { spotR.animateTo(r.right, Motion.SpotlightSpring) }
                launch { spotB.animateTo(r.bottom, Motion.SpotlightSpring) }
                launch { spotRadius.animateTo(radius, Motion.SpotlightSpring) }
            }
        }
    }
    Box(
        Modifier.fillMaxSize()
            .graphicsLayer { alpha = overlayAlpha.value }
            .onSizeChanged {
                canvasWidth = it.width.toFloat()
                measuredHeight = it.height.toFloat()
            }
            .pointerInput(Unit) { detectTapGestures { } },
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val path = Path().apply {
                fillType = PathFillType.EvenOdd
                addRect(Rect(Offset.Zero, size))
                if (spotReady && spotR.value > spotL.value && spotB.value > spotT.value) {
                    val r = Rect(spotL.value, spotT.value, spotR.value, spotB.value)
                    addRoundRect(RoundRect(r, CornerRadius(spotRadius.value)))
                }
            }
            drawPath(path, dim)
        }
        // The caption goes on the side of the screen the highlight is not on.
        val low = visible != null && visible.center.y > height / 2
        Surface(
            Modifier.align(if (low) Alignment.TopCenter else Alignment.BottomCenter).systemBarsPadding().padding(Gutter).fillMaxWidth(),
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surface,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
            tonalElevation = 6.dp,
        ) {
            AnimatedContent(
                targetState = step,
                transitionSpec = {
                    fadeIn(tween(fadeDuration(Motion.FastMs, reduced))) togetherWith
                        fadeOut(tween(fadeDuration(100, reduced)))
                },
                label = "tourStep",
            ) { activeStep ->
                val active = TOUR[activeStep]
                val activePos = (activeSteps.indexOf(activeStep) + 1).coerceAtLeast(1)
                val prevEnabled = nextTourStep(activeStep, -1, TOUR.size, ui.tourMissing) != null
                val nextEnabled = nextTourStep(activeStep, 1, TOUR.size, ui.tourMissing) != null
                Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Muted("$activePos/$total", small = true)
                    Text(active.title, style = MaterialTheme.typography.titleMedium)
                    Text(active.text, style = MaterialTheme.typography.bodyMedium)
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        LButton("Bỏ qua", model::endTour, kind = Kind.Quiet)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (prevEnabled) LButton("Trước", model::tourPrev, kind = Kind.Quiet)
                            LButton(if (nextEnabled) "Tiếp" else "Xong", model::tourNext)
                        }
                    }
                }
            }
        }
    }
}

/** The bar under the top bar while the sample data is shown. */
@Composable
fun SampleBar(model: LumusModel) {
    Column {
        Row(
            Modifier.fillMaxWidth()
                .background(MaterialTheme.colorScheme.primaryContainer)
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                .padding(start = Gutter, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Đang xem dữ liệu mẫu", Modifier.weight(1f), style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onPrimaryContainer,
            )
            LButton("Thoát", model::exitSample, kind = Kind.Quiet)
        }
        Hairline()
    }
}
