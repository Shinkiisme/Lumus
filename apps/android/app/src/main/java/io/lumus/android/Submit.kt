package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import android.annotation.SuppressLint
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import java.io.ByteArrayInputStream
import java.io.File
import java.net.URI
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.FitNhomChoice
import uniffi.lumus_core.FitNhomInfo
import uniffi.lumus_core.SubmitConsent
import uniffi.lumus_core.SubmitForm
import uniffi.lumus_core.SubmitInfo
import uniffi.lumus_core.SubmitOutcome
import uniffi.lumus_core.SubmitReview
import uniffi.lumus_core.WebLoginCheck
import uniffi.lumus_core.verifyCoursesWebSession

const val SUBMIT_MAX_BYTES: Long = 128L * 1024 * 1024

/** A file the student picked: copied into the app cache under its own name, as the core wants a path. */
data class SubmitPicked(val name: String, val path: String)

fun submitCacheRoot(context: Context) = File(context.cacheDir, "submit")

/** Copies the picked document to cache/submit/<n>/<name>; null when it exceeds 128 MiB or cannot be read. */
fun copySubmitPicked(context: Context, uri: Uri, n: Int): SubmitPicked? = try {
    var display: String? = null
    var reportedSize: Long? = null
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
        if (it.moveToFirst()) {
            if (!it.isNull(0)) display = it.getString(0)
            if (!it.isNull(1)) reportedSize = it.getLong(1)
        }
    }
    if (reportedSize != null && reportedSize!! > SUBMIT_MAX_BYTES) {
        null
    } else {
        // The provider chooses DISPLAY_NAME: keep only a plain file name so it cannot leave the cache folder.
        val name = (display ?: uri.lastPathSegment ?: "")
            .substringAfterLast('/').substringAfterLast('\\').trim()
            .takeUnless { it.isEmpty() || it == "." || it == ".." } ?: "tep"
        val slot = File(submitCacheRoot(context), n.toString()).apply { mkdirs() }
        val target = File(slot, name)
        try {
            var total = 0L
            context.contentResolver.openInputStream(uri)!!.use { input ->
                target.outputStream().use { out ->
                    val buf = ByteArray(16384)
                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        total += read
                        if (total > SUBMIT_MAX_BYTES) {
                            throw IllegalStateException("File exceeds 128 MiB")
                        }
                        out.write(buf, 0, read)
                    }
                }
            }
            SubmitPicked(name, target.absolutePath)
        } catch (_: Exception) {
            target.delete()
            slot.delete()
            null
        }
    }
} catch (_: Exception) {
    null
}

fun mib(bytes: Long): String = if (bytes >= 1 shl 20) "%.1f MiB".format(bytes / 1048576.0) else "%.0f KiB".format(bytes / 1024.0)

/** "Nộp bài" on a deadline's detail: opens the submit sheet. Only assignments are submitted here. */
@Composable
fun SubmitEntry(d: Deadline, model: LumusModel, primary: Boolean = false) {
    if (!canSubmit(d.site, d.quiz)) return
    LButton(
        "Nộp bài",
        { if (model.sampling) model.notify("Đang xem dữ liệu mẫu, không nộp bài thật.") else model.openSubmit(d) },
        Modifier.fillMaxWidth(),
        kind = if (primary) Kind.Primary else Kind.Tint,
    )
}

sealed interface SubmitStep {
    data object Compose : SubmitStep
    data class Review(
        val review: SubmitReview,
        val draft: Boolean,
        val text: String,
        val added: List<SubmitPicked>,
        val removed: List<String>,
        val fitnhomKind: FitNhomChoice?,
        val fitnhomMembers: List<ULong>,
    ) : SubmitStep
    data class Done(val outcome: SubmitOutcome) : SubmitStep
}

data class SubmitSession(
    val deadline: Deadline,
    val form: SubmitForm? = null,
    val error: String? = null,
    val busy: Boolean = false,
    val step: SubmitStep = SubmitStep.Compose,
    val text: String = "",
    val picked: List<SubmitPicked> = emptyList(),
    val removed: List<String> = emptyList(),
    val fitnhomKind: FitNhomChoice? = null,
    val fitnhomMembers: List<ULong> = emptyList(),
    val fitnhomQuery: String = "",
)

internal fun SubmitSession.applyPreset(fit: FitNhomInfo): SubmitSession {
    val choice = fit.presetKind ?: return this
    if (busy || step != SubmitStep.Compose || fit.selectedKind != null || fitnhomKind != null) return this
    val members = if (choice == FitNhomChoice.GROUP) {
        fit.presetMembers.filter { id -> fit.options.any { it.id == id } }.distinct().sorted()
            .ifEmpty { return this }
    } else emptyList()
    return copy(fitnhomKind = choice, fitnhomMembers = members, fitnhomQuery = "", error = null)
}

internal fun sameCoursesOrigin(raw: String, siteUrl: String): Boolean {
    val site = runCatching { URI(siteUrl) }.getOrNull() ?: return false
    val uri = runCatching { URI(raw) }.getOrNull() ?: return false
    val siteHost = site.host?.lowercase() ?: return false
    val host = uri.host?.lowercase() ?: return false
    return uri.scheme == "https" &&
        uri.rawUserInfo == null &&
        (uri.port == -1 || uri.port == 443) &&
        host == siteHost
}

internal fun siteCookieDomains(host: String): List<String?> {
    val clean = host.trim().trimEnd('.').lowercase()
    if (clean.isEmpty()) return listOf(null)
    val parts = clean.split('.')
    return buildList {
        add(null)
        add(clean)
        add(".$clean")
        if (parts.size >= 5) {
            add("." + parts.drop(1).joinToString("."))
        }
    }.distinct()
}

internal fun allowedCoursesUrl(raw: String, siteUrl: String): Boolean {
    if (raw == "about:blank") return true
    if (sameCoursesOrigin(raw, siteUrl)) return true
    val uri = runCatching { URI(raw) }.getOrNull() ?: return false
    val host = uri.host?.lowercase() ?: return false
    val path = uri.rawPath ?: ""
    if (uri.scheme != "https" || uri.rawUserInfo != null || (uri.port != -1 && uri.port != 443)) {
        return false
    }
    return host in setOf(
        "sso.hcmus.edu.vn",
        "id.hcmus.edu.vn",
        "cas.hcmus.edu.vn",
        "login.hcmus.edu.vn",
        "accounts.google.com",
        "accounts.youtube.com",
        "oauth2.googleapis.com",
        "login.microsoftonline.com",
        "login.live.com",
        "login.microsoft.com",
        "account.live.com",
    ) ||
        host.endsWith(".msauth.net") ||
        host.endsWith(".msftauth.net") ||
        (host in setOf("www.google.com", "www.recaptcha.net") &&
            (path.startsWith("/recaptcha/") || path.startsWith("/accounts/")))
}

internal enum class SubmitStage { Compose, Review, Done }

internal fun SubmitStep.stage(): SubmitStage = when (this) {
    SubmitStep.Compose -> SubmitStage.Compose
    is SubmitStep.Review -> SubmitStage.Review
    is SubmitStep.Done -> SubmitStage.Done
}

internal enum class SubmitDismissAction { Ignore, BackToCompose, ConfirmDiscard, Close }

internal fun isSubmitDirty(session: SubmitSession, info: SubmitInfo?): Boolean {
    if (info == null || info.webUrl != null || session.step !is SubmitStep.Compose) return false
    val fitDirty = info.fitnhomInfo?.let { fit ->
        val normNew = if (session.fitnhomKind == FitNhomChoice.GROUP) {
            session.fitnhomMembers.distinct().sorted()
        } else {
            emptyList()
        }
        val normOld = fit.selectedMembers.distinct().sorted()
        session.fitnhomKind != fit.selectedKind || normNew != normOld
    } ?: false
    return session.text != info.text.orEmpty() ||
        session.picked.isNotEmpty() ||
        session.removed.isNotEmpty() ||
        fitDirty
}

internal fun submitDismissAction(busy: Boolean, stage: SubmitStage, dirty: Boolean): SubmitDismissAction = when {
    busy -> SubmitDismissAction.Ignore
    stage == SubmitStage.Review -> SubmitDismissAction.BackToCompose
    stage == SubmitStage.Compose && dirty -> SubmitDismissAction.ConfirmDiscard
    else -> SubmitDismissAction.Close
}

internal fun submitDismissAction(busy: Boolean, step: SubmitStep, dirty: Boolean): SubmitDismissAction =
    submitDismissAction(busy, step.stage(), dirty)

@OptIn(ExperimentalMaterial3Api::class)
internal fun shouldAllowSheetTransition(
    target: SheetValue,
    busy: Boolean,
    stage: SubmitStage,
    dirty: Boolean,
    onBackToCompose: () -> Unit,
    onConfirmDiscard: () -> Unit,
): Boolean {
    if (target != SheetValue.Hidden) return true
    return when (submitDismissAction(busy, stage, dirty)) {
        SubmitDismissAction.Ignore -> false
        SubmitDismissAction.BackToCompose -> {
            onBackToCompose()
            false
        }
        SubmitDismissAction.ConfirmDiscard -> {
            onConfirmDiscard()
            false
        }
        SubmitDismissAction.Close -> true
    }
}

@OptIn(ExperimentalMaterial3Api::class)
internal fun shouldAllowSheetTransition(
    target: SheetValue,
    busy: Boolean,
    step: SubmitStep,
    dirty: Boolean,
    onBackToCompose: () -> Unit,
    onConfirmDiscard: () -> Unit,
): Boolean = shouldAllowSheetTransition(target, busy, step.stage(), dirty, onBackToCompose, onConfirmDiscard)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubmitSheet(session: SubmitSession, model: LumusModel, sample: Boolean) {
    val context = LocalContext.current
    val d = session.deadline
    val info = remember(session.form) { session.form?.info() }
    val dirty = isSubmitDirty(session, info)
    val confirmDiscardState = remember { mutableStateOf(false) }
    LaunchedEffect(d.site, d.id) { confirmDiscardState.value = false }
    val latestBusy = rememberUpdatedState(session.busy)
    val latestStep = rememberUpdatedState(session.step)
    val latestDirty = rememberUpdatedState(dirty)
    val latestModel = rememberUpdatedState(model)
    val confirmChange = remember {
        { target: SheetValue ->
            shouldAllowSheetTransition(
                target = target,
                busy = latestBusy.value,
                step = latestStep.value,
                dirty = latestDirty.value,
                onBackToCompose = { latestModel.value.backSubmitToCompose() },
                onConfirmDiscard = { confirmDiscardState.value = true },
            )
        }
    }
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true, confirmValueChange = confirmChange)
    var webLoginInfo by remember(d.site, d.id) { mutableStateOf<SubmitInfo?>(null) }

    val chooser = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        model.addSubmitFiles(uris)
    }

    val handleDismiss = {
        when (submitDismissAction(latestBusy.value, latestStep.value, latestDirty.value)) {
            SubmitDismissAction.Ignore -> Unit
            SubmitDismissAction.BackToCompose -> latestModel.value.backSubmitToCompose()
            SubmitDismissAction.ConfirmDiscard -> confirmDiscardState.value = true
            SubmitDismissAction.Close -> latestModel.value.closeSubmit()
        }
    }

    webLoginInfo?.let { loginInfo ->
        CoursesWebLoginDialog(
            siteKey = d.site,
            info = loginInfo,
            onDone = {
                webLoginInfo = null
                model.openSubmit(d)
            },
            onClose = { webLoginInfo = null },
        )
    }

    ModalBottomSheet(
        onDismissRequest = handleDismiss,
        sheetState = state,
        properties = ModalBottomSheetProperties(shouldDismissOnBackPress = false),
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        BackHandler(enabled = true) { handleDismiss() }
        if (confirmDiscardState.value) {
            AlertDialog(
                onDismissRequest = { confirmDiscardState.value = false },
                containerColor = MaterialTheme.colorScheme.surface,
                title = { Text("Bỏ bài đang soạn?") },
                text = { Text("Nội dung và tệp bạn vừa chỉnh sẽ không được giữ lại.") },
                confirmButton = {
                    TextButton({
                        confirmDiscardState.value = false
                        model.closeSubmit()
                    }) {
                        Text("Rời khỏi", color = MaterialTheme.colorScheme.error)
                    }
                },
                dismissButton = {
                    TextButton({ confirmDiscardState.value = false }) { Text("Ở lại") }
                },
            )
        }
        FadingColumn(
            color = MaterialTheme.colorScheme.surface,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("Nộp bài", style = MaterialTheme.typography.titleLarge)
            Muted(d.title)
            val outcome = (session.step as? SubmitStep.Done)?.outcome
            if ((info == null && session.error == null) || session.busy) {
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            when {
                outcome != null -> {
                    Text(outcome.message)
                    LButton("Xong", { model.closeSubmit() }, Modifier.fillMaxWidth())
                }
                info == null || info.webUrl != null -> {
                    if (info == null && session.error == null) Muted("Đang kiểm tra quyền nộp bài trên Courses…")
                    session.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    if (info?.webUrl != null) Muted(
                        when {
                            info.needsWebLogin -> "Đăng nhập phiên web Courses trong cửa sổ tích hợp (dùng lại khi còn hiệu lực) để chọn cá nhân/nhóm và nộp bài, hoặc mở trên Courses."
                            info.fitnhom -> "Bài này chọn làm một mình hoặc theo nhóm và đọc cam kết trên Courses."
                            else -> "Bài này dùng biểu mẫu chưa hỗ trợ trong Lumus."
                        },
                    )
                    val url = info?.webUrl ?: d.page
                    if (info?.needsWebLogin == true) {
                        LButton("Đăng nhập phiên web Courses", { webLoginInfo = info }, Modifier.fillMaxWidth())
                        if (url.isNotEmpty()) TextButton({ openLink(context, url) }, Modifier.fillMaxWidth()) { Text("Mở trên Courses") }
                    } else if (info != null || session.error != null) {
                        if (url.isNotEmpty()) LButton("Mở trên Courses", { openLink(context, url) }, Modifier.fillMaxWidth(), leading = icon("open"))
                    }
                }
                session.step is SubmitStep.Review -> ReviewStep(
                    info, session.step, session.deadline, sample, session.error, session.busy, model::backSubmitToCompose, model::sendSubmit,
                )
                else -> ComposeStep(
                    info, session.text, model::setSubmitText, session.picked, session.removed,
                    session.fitnhomKind, session.fitnhomMembers, session.fitnhomQuery,
                    onPreset = model::applySubmitPreset,
                    onFitNhomKind = model::setSubmitFitNhomKind,
                    onFitNhomQuery = model::setSubmitFitNhomQuery,
                    onFitNhomToggle = model::toggleSubmitFitNhomMember,
                    session.error, session.busy,
                    onToggleRemove = model::toggleSubmitRemove,
                    onRemovePicked = model::removeSubmitPicked,
                    pick = { chooser.launch(arrayOf("*/*")) },
                    review = model::reviewSubmit,
                    open = { openLink(context, d.page) },
                    hasPage = d.page.isNotEmpty(),
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@SuppressLint("SetJavaScriptEnabled")
@Composable
private fun CoursesWebLoginDialog(siteKey: String, info: SubmitInfo, onDone: () -> Unit, onClose: () -> Unit) {
    val context = LocalContext.current
    val cookieAuthority = remember(context) { (context.applicationContext as LumusApp).cookieAuthority }
    val scope = rememberCoroutineScope()
    var finished by remember { mutableStateOf(false) }
    var wrongAccount by remember { mutableStateOf(false) }
    var blockedNav by remember { mutableStateOf(false) }
    var probeError by remember { mutableStateOf<String?>(null) }
    var clearError by remember { mutableStateOf<String?>(null) }
    var verifying by remember { mutableStateOf(false) }
    var clearing by remember { mutableStateOf(false) }
    var reloadKey by remember { mutableStateOf(0) }

    fun verifySession() {
        if (finished || clearing || verifying) return
        verifying = true
        probeError = null
        scope.launch {
            try {
                when (withContext(Dispatchers.IO) { verifyCoursesWebSession(siteKey, info.account) }) {
                    WebLoginCheck.VERIFIED -> {
                        if (!finished && !clearing) {
                            wrongAccount = false
                            probeError = null
                            blockedNav = false
                            finished = true
                            onDone()
                        }
                    }
                    WebLoginCheck.WRONG_ACCOUNT -> {
                        wrongAccount = true
                        probeError = null
                    }
                    WebLoginCheck.NEEDS_LOGIN -> {
                        probeError = null
                    }
                    WebLoginCheck.FAILED -> {
                        probeError = "Chưa xác minh được phiên đăng nhập Courses. Hãy thử kiểm tra lại."
                    }
                }
            } finally {
                verifying = false
            }
        }
    }

    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Scaffold(
            topBar = {
                TopAppBar(
                    colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                    title = { Text("Phiên web Courses") },
                    navigationIcon = { IconButton(onClick = onClose) { Icon(icon("close"), "Đóng") } },
                )
            },
        ) { padding ->
            Column(Modifier.padding(padding).fillMaxSize()) {
                if (verifying) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                }
                if (blockedNav) {
                    Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            "Đã chặn chuyển hướng tới trang ngoài danh sách đăng nhập Courses được phép.",
                            color = MaterialTheme.colorScheme.error,
                        )
                        LButton(
                            "Tải lại trang Courses",
                            {
                                blockedNav = false
                                probeError = null
                                clearError = null
                                reloadKey++
                            },
                            Modifier.fillMaxWidth(),
                            enabled = !clearing,
                        )
                    }
                }
                probeError?.let { msg ->
                    Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(msg, color = MaterialTheme.colorScheme.error)
                        LButton(
                            "Thử kiểm tra lại",
                            { verifySession() },
                            Modifier.fillMaxWidth(),
                            enabled = !verifying && !clearing,
                        )
                    }
                }
                if (wrongAccount) {
                    Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            "Phiên web đang đăng nhập tài khoản khác với tài khoản trong Lumus. Hãy đăng xuất và đăng nhập đúng tài khoản.",
                            color = MaterialTheme.colorScheme.error,
                        )
                        clearError?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                        LButton(
                            "Xoá phiên web và thử lại",
                            {
                                if (clearing) return@LButton
                                clearing = true
                                clearError = null
                                scope.launch {
                                    val cleared = cookieAuthority.clearCoursesSite(info.siteUrl)
                                    clearing = false
                                    if (cleared) {
                                        wrongAccount = false
                                        probeError = null
                                        blockedNav = false
                                        finished = false
                                        reloadKey++
                                    } else {
                                        clearError = "Chưa xoá hết cookie phiên Courses cũ. Hãy xoá dữ liệu WebView hoặc thử lại."
                                    }
                                }
                            },
                            Modifier.fillMaxWidth(),
                            enabled = !clearing,
                        )
                    }
                }
                androidx.compose.runtime.key(reloadKey) {
                    AndroidView(
                        modifier = Modifier.fillMaxSize(),
                        factory = { ctx ->
                            WebView(ctx).apply {
                                settings.javaScriptEnabled = true
                                settings.domStorageEnabled = true
                                settings.allowFileAccess = false
                                settings.allowContentAccess = false
                                webViewClient = object : WebViewClient() {
                                    override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                                        val allowed = allowedCoursesUrl(req.url.toString(), info.siteUrl)
                                        if (!allowed && req.isForMainFrame) {
                                            blockedNav = true
                                        }
                                        return !allowed
                                    }

                                    override fun shouldInterceptRequest(view: WebView, req: WebResourceRequest): WebResourceResponse? {
                                        if (req.isForMainFrame && !allowedCoursesUrl(req.url.toString(), info.siteUrl)) {
                                            view.post {
                                                view.stopLoading()
                                                blockedNav = true
                                            }
                                            return WebResourceResponse(
                                                "text/plain",
                                                "utf-8",
                                                403,
                                                "Forbidden",
                                                emptyMap(),
                                                ByteArrayInputStream(ByteArray(0)),
                                            )
                                        }
                                        return super.shouldInterceptRequest(view, req)
                                    }

                                    override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) {
                                        if (!allowedCoursesUrl(url, info.siteUrl)) {
                                            view.stopLoading()
                                            blockedNav = true
                                        }
                                    }

                                    override fun onPageFinished(view: WebView, url: String) {
                                        if (finished || clearing || verifying || blockedNav || !sameCoursesOrigin(url, info.siteUrl)) return
                                        if (url.contains("/login/", ignoreCase = true)) return
                                        val js = """
                                            (() => {
                                              if (window !== window.top) return '';
                                              const cfg = window.M && window.M.cfg;
                                              if (!cfg || typeof cfg.sesskey !== 'string' || !cfg.sesskey) return '';
                                              return 'ready';
                                            })();
                                        """.trimIndent()
                                        view.evaluateJavascript(js) { raw ->
                                            if (finished || clearing || verifying || blockedNav) return@evaluateJavascript
                                            val currentUrl = view.url.orEmpty()
                                            if (!sameCoursesOrigin(currentUrl, info.siteUrl) || currentUrl.contains("/login/", ignoreCase = true)) {
                                                return@evaluateJavascript
                                            }
                                            if (raw?.trim('"') != "ready") return@evaluateJavascript
                                            val cookies = CookieManager.getInstance()
                                            cookies.flush()
                                            val hasSession = cookies.getCookie("${info.siteUrl}/mod/assign/view.php")
                                                .orEmpty()
                                                .contains("MoodleSession")
                                            if (hasSession) {
                                                verifySession()
                                            }
                                        }
                                    }
                                }
                                loadUrl("${info.siteUrl}/my/")
                            }
                        },
                        onRelease = { view ->
                            view.stopLoading()
                            view.destroy()
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun ComposeStep(
    info: SubmitInfo, text: String, onText: (String) -> Unit, picked: List<SubmitPicked>, removed: List<String>,
    fitnhomKind: FitNhomChoice?, fitnhomMembers: List<ULong>, fitnhomQuery: String,
    onPreset: () -> Unit,
    onFitNhomKind: (FitNhomChoice) -> Unit, onFitNhomQuery: (String) -> Unit, onFitNhomToggle: (ULong) -> Unit,
    error: String?, busy: Boolean, onToggleRemove: (String) -> Unit, onRemovePicked: (SubmitPicked) -> Unit,
    pick: () -> Unit, review: (Boolean) -> Unit, open: () -> Unit, hasPage: Boolean,
) {
    val limits = buildList {
        add("Tối đa ${info.maxFiles} tệp, tổng 128 MiB")
        if (info.maxBytes > 0uL) add("mỗi tệp ${mib(info.maxBytes.toLong())}")
        if (info.extensions.isNotBlank()) add("loại ${info.extensions}")
        if (info.maxWords > 0uL) add("văn bản tối đa ${info.maxWords} từ")
    }.joinToString(", ")
    if (info.group) Muted("Bài nhóm: thay đổi nội dung ảnh hưởng cả nhóm.")
    info.fitnhomInfo?.let { fit ->
        if (fit.selectedKind == null && fitnhomKind == null && fit.presetKind != null) {
            if (fit.missingMembers > 0uL) {
                Muted("${fit.missingMembers} thành viên nhóm cũ không có trong danh sách lớp này.", small = true)
            }
            val solo = fit.presetKind == FitNhomChoice.SOLO
            if (solo || fit.presetMembers.isNotEmpty()) {
                LButton(
                    if (solo) "Dùng lại lựa chọn làm một mình" else "Dùng nhóm gần nhất của môn này",
                    onPreset, Modifier.fillMaxWidth(), kind = Kind.Tint, enabled = !busy,
                )
            }
        }
        FitNhomPicker(fit, fitnhomKind, fitnhomMembers, fitnhomQuery, busy, onFitNhomKind, onFitNhomQuery, onFitNhomToggle)
    }
    if (info.allowText) LumusTextField(
        text,
        onText,
        Modifier.fillMaxWidth(),
        label = "Nội dung",
        placeholder = "Nhập nội dung bài nộp…",
        minLines = 4,
        enabled = !busy,
        nested = true,
    )
    if (info.files.isNotEmpty() || picked.isNotEmpty()) {
        Group {
            info.files.forEachIndexed { i, name ->
                if (i > 0) Hairline(start = Gutter)
                val gone = name in removed
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (gone) "$name (sẽ bỏ)" else name,
                        Modifier.weight(1f),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        color = if (gone) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                    )
                    TextButton({ onToggleRemove(name) }, enabled = !busy) { Text(if (gone) "Giữ lại" else "Bỏ tệp") }
                }
            }
            picked.forEachIndexed { i, p ->
                if (i > 0 || info.files.isNotEmpty()) Hairline(start = Gutter)
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("${p.name} (mới)", Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    TextButton({ onRemovePicked(p) }, enabled = !busy) { Text("Bỏ") }
                }
            }
        }
    }
    LButton("Chọn tệp", pick, Modifier.fillMaxWidth(), kind = Kind.Tint, leading = icon("plus"), enabled = !busy)
    Muted(limits, small = true)
    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    if (info.draftEnabled) LButton("Lưu nháp", { review(true) }, Modifier.fillMaxWidth(), kind = Kind.Tint, enabled = !busy)
    LButton("Nộp bài", { review(false) }, Modifier.fillMaxWidth(), enabled = !busy)
    if (hasPage) TextButton(open, Modifier.fillMaxWidth()) { Text("Mở trên Courses") }
}

@Composable
private fun FitNhomPicker(
    fit: FitNhomInfo,
    kind: FitNhomChoice?,
    members: List<ULong>,
    query: String,
    busy: Boolean,
    onKind: (FitNhomChoice) -> Unit,
    onQuery: (String) -> Unit,
    onToggle: (ULong) -> Unit,
) {
    Text("Thành viên nhóm", style = MaterialTheme.typography.titleMedium)
    Muted("Bắt buộc chọn hình thức nộp bài.", small = true)
    Group {
        listOf(
            FitNhomChoice.SOLO to "Em làm một mình",
            FitNhomChoice.GROUP to "Bài nhóm",
        ).forEachIndexed { idx, (choice, label) ->
            if (idx > 0) Hairline(start = Gutter)
            val selected = kind == choice
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(RowPad))
                    .selectable(selected = selected, enabled = !busy, role = Role.RadioButton) { onKind(choice) }
                    .padding(horizontal = Gutter),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(selected = selected, onClick = null, enabled = !busy)
                Text(label, Modifier.padding(start = 8.dp))
            }
        }
    }
    if (kind == FitNhomChoice.GROUP) {
        val chosen = fit.options.filter { it.id in members }
        if (chosen.isEmpty()) {
            Muted("Chưa chọn bạn nào.", small = true)
        } else {
            Group {
                chosen.forEachIndexed { i, m ->
                    if (i > 0) Hairline(start = Gutter)
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(m.label, Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        TextButton({ onToggle(m.id) }, enabled = !busy) { Text("Bỏ") }
                    }
                }
            }
        }
        LumusTextField(
            query,
            onQuery,
            Modifier.fillMaxWidth(),
            placeholder = "Gõ MSSV hoặc họ tên…",
            singleLine = true,
            enabled = !busy,
            nested = true,
        )
        val key = searchKey(query)
        val filtered = fit.options
            .mapIndexedNotNull { idx, m ->
                val norm = searchKey(m.label)
                val rank = when {
                    key.isEmpty() -> 0
                    norm.startsWith(key) -> 3
                    norm.split(' ', '-', '–', '_').any { it.startsWith(key) } -> 2
                    key in norm -> 1
                    else -> return@mapIndexedNotNull null
                }
                Triple(rank, idx, m)
            }
            .sortedWith(compareByDescending<Triple<Int, Int, uniffi.lumus_core.FitNhomOption>> { it.first }.thenBy { it.second })
            .map { it.third }
        if (filtered.isEmpty()) {
            Muted("Không tìm thấy bạn cùng lớp phù hợp.", small = true)
        } else {
            Group {
                androidx.compose.runtime.key(query) {
                    val state = rememberLazyListState()
                    ScrollFadeBox(
                        state,
                        modifier = Modifier.fillMaxWidth().heightIn(max = 240.dp),
                        color = MaterialTheme.colorScheme.surface,
                        fadeHeight = 24.dp,
                    ) {
                        LazyColumn(Modifier.fillMaxWidth(), state) {
                            itemsIndexed(filtered, key = { _, m -> m.id.toLong() }) { i, m ->
                                if (i > 0) Hairline(start = Gutter)
                                Confirm(m.label, m.id in members, enabled = !busy) { onToggle(m.id) }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun fitnhomSummary(fit: FitNhomInfo, kind: FitNhomChoice?, members: List<ULong>): String = when (kind) {
    FitNhomChoice.SOLO -> "Em làm một mình"
    FitNhomChoice.GROUP -> "Bài nhóm: " + fit.options.filter { it.id in members }.joinToString(", ") { it.label }
    null -> "Chưa chọn"
}

@Composable
private fun ReviewStep(
    info: SubmitInfo, s: SubmitStep.Review, deadline: Deadline, sample: Boolean,
    error: String?, busy: Boolean, back: () -> Unit, send: (SubmitConsent) -> Unit,
) {
    val overwrites = s.review.overwrites()
    val sizes = s.review.sizes()
    var sure by remember { mutableStateOf(false) }
    var overwrite by remember { mutableStateOf(false) }
    var group by remember { mutableStateOf(false) }
    var statement by remember { mutableStateOf(false) }
    Text(if (s.draft) "Xem lại trước khi lưu nháp" else "Xem lại trước khi nộp", style = MaterialTheme.typography.titleMedium)
    Requirements(deadline, sample, s.review)
    info.fitnhomInfo?.let { fit ->
        val normNew = if (s.fitnhomKind == FitNhomChoice.GROUP) s.fitnhomMembers.distinct().sorted() else emptyList()
        val changed = s.fitnhomKind != fit.selectedKind || normNew != fit.selectedMembers.distinct().sorted()
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Thành viên nhóm", style = MaterialTheme.typography.labelLarge)
                if (changed && fit.selectedKind != null) {
                    Text(
                        "Cũ: " + fitnhomSummary(fit, fit.selectedKind, fit.selectedMembers),
                        color = MaterialTheme.colorScheme.error,
                    )
                }
                Text(fitnhomSummary(fit, s.fitnhomKind, normNew))
            }
        }
    }
    val kept = info.files.filter { it !in s.removed }
    if (kept.isNotEmpty() || s.added.isNotEmpty() || s.removed.isNotEmpty()) {
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                kept.forEach { Text("Giữ: $it") }
                s.added.forEachIndexed { i, p -> Text("Thêm: ${p.name}" + sizes.getOrNull(i)?.let { " (${mib(it.toLong())})" }.orEmpty()) }
                s.removed.forEach { Text("Bỏ: $it", color = MaterialTheme.colorScheme.error) }
            }
        }
    }
    val oldText = info.text
    if (oldText != null && oldText != s.text || s.text.isNotEmpty()) {
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (oldText != null && oldText != s.text) {
                    Text("Nội dung cũ (sẽ thay thế)", color = MaterialTheme.colorScheme.error)
                    Muted(oldText)
                }
                if (s.text.isNotEmpty()) {
                    Text(if (oldText == s.text) "Giữ nguyên nội dung" else "Nội dung mới", style = MaterialTheme.typography.labelLarge)
                    Text(s.text)
                } else if (oldText != null) {
                    Text("Sẽ bỏ phần văn bản.", color = MaterialTheme.colorScheme.error)
                }
            }
        }
    }
    info.statement?.let { Muted(it) }
    Confirm("Tôi đã xem lại và muốn ${if (s.draft) "lưu nháp" else "nộp bài"}.", sure, enabled = !busy) { sure = it }
    if (overwrites) Confirm("Thay nội dung đã lưu trên Courses.", overwrite, enabled = !busy) { overwrite = it }
    if (info.group) Confirm("Đây là bài nhóm, thay đổi áp dụng cho cả nhóm.", group, enabled = !busy) { group = it }
    if (info.statement != null) Confirm("Tôi đồng ý với cam kết ở trên.", statement, enabled = !busy) { statement = it }
    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    val ready = sure && (overwrite || !overwrites) && (group || !info.group) && (statement || info.statement == null)
    LButton(if (s.draft) "Lưu nháp" else "Nộp bài", { send(SubmitConsent(sure, group, overwrite, statement)) },
        Modifier.fillMaxWidth(), enabled = ready && !busy)
    LButton("Quay lại sửa", back, Modifier.fillMaxWidth(), kind = Kind.Quiet, enabled = !busy)
}

@Composable
private fun Confirm(label: String, checked: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().rowBleed().heightIn(min = 48.dp).toggleable(checked, enabled = enabled, role = Role.Checkbox, onValueChange = onChange).padding(horizontal = RowPad),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked, null, enabled = enabled)
        Text(label, Modifier.padding(start = 8.dp))
    }
}
