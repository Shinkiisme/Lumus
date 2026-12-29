package io.lumus.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.lumus_core.Deadline

private val GutterGap = 14.dp

/** A page column that stays readable on wide screens. */
fun Modifier.page(): Modifier = fillMaxWidth().wrapContentWidth(Alignment.CenterHorizontally).widthIn(max = 640.dp)

/** Chrome with no room to grow (the bottom bar, the week strip) stops at [max] times the text size. */
@Composable
fun CappedFontScale(max: Float, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(
        LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(max)),
        content = content,
    )
}

/**
 * The time or date on the left, what happens then on the right. With very large text the two stack,
 * so the content keeps the full width.
 */
@Composable
fun GutterRow(
    modifier: Modifier = Modifier,
    gutter: @Composable ColumnScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val scale = LocalDensity.current.fontScale
    if (scale >= 1.5f) {
        Column(modifier.fillMaxWidth().padding(horizontal = Edge)) {
            gutter()
            content()
        }
    } else {
        Row(modifier.fillMaxWidth().padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(GutterGap)) {
            // The time or date sits on the same line as the first words beside it.
            Column(Modifier.width(46.dp * scale.coerceAtLeast(1f)).alignByBaseline(), content = gutter)
            Column(Modifier.weight(1f).alignByBaseline(), content = content)
        }
    }
}

/** A hairline over the content column only, leaving the gutter clear. */
@Composable
fun ContentHairline() {
    val scale = LocalDensity.current.fontScale
    val start = if (scale >= 1.5f) Edge else Edge + 46.dp * scale.coerceAtLeast(1f) + GutterGap
    Hairline(Modifier.padding(start = start, end = Edge))
}

@Composable
fun GutterTime(text: String, color: androidx.compose.ui.graphics.Color) = Text(
    text,
    style = MaterialTheme.typography.bodyMedium,
    fontWeight = FontWeight.SemiBold,
    color = color,
    maxLines = 2,
)

/** A piece of work as text on the page: its name, one line about it, and the circle that ticks it off. */
@Composable
fun WorkRow(
    title: String,
    details: AnnotatedString,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    faded: Boolean = false,
    tick: (@Composable () -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth().rowBleed().then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = RowPad).heightIn(min = 56.dp),
    ) {
        Column(Modifier.weight(1f).padding(top = 12.dp, bottom = 12.dp, end = 4.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                title,
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.SemiBold,
                color = if (faded) colors.onSurfaceVariant else colors.onSurface,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            if (details.isNotEmpty()) {
                Text(details, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
            }
        }
        if (tick != null) Box(Modifier.padding(top = 14.dp)) { tick() }
    }
}

/** A lead word or time in its own colour, then the rest. */
fun leadText(lead: String, color: androidx.compose.ui.graphics.Color, rest: String): AnnotatedString = buildAnnotatedString {
    withStyle(SpanStyle(color = color, fontWeight = FontWeight.SemiBold)) { append(lead) }
    if (rest.isNotEmpty()) {
        append("  ")
        append(rest)
    }
}

/** Sign-in for the Courses sites still signed out, as plain lines on the page. */
@Composable
fun SignInLines(ui: UiState, model: LumusModel, text: (String) -> String? = { "Đăng nhập Courses $it để cập nhật deadline." }) {
    // With no source at all, signing in is what the page is for.
    val noSource = !ui.hasDeadlineSource && !ui.hasTimetable
    pendingSignInSites(ui.sites).forEachIndexed { index, site ->
        Column(Modifier.fillMaxWidth()) {
            val connecting = site.key in ui.connectingSites
            text(site.name)?.let {
                Text(if (connecting) "Courses ${site.name} đang hoàn tất ở nền…" else it, style = MaterialTheme.typography.bodyMedium)
            }
            androidx.compose.material3.Button(
                { model.startLogin(site) },
                Modifier.padding(top = 6.dp).heightIn(min = 44.dp),
                enabled = !connecting,
                colors = if (noSource && index == 0) androidx.compose.material3.ButtonDefaults.buttonColors()
                else androidx.compose.material3.ButtonDefaults.filledTonalButtonColors(
                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                    contentColor = MaterialTheme.colorScheme.primary,
                ),
            ) { Text(if (connecting) "Đang đồng bộ…" else "Đăng nhập Courses ${site.name}") }
        }
    }
}
