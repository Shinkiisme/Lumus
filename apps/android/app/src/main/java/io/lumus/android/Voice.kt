package io.lumus.android

import android.Manifest.permission.RECORD_AUDIO
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.*
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.VoiceProgress
import uniffi.lumus_core.VoiceSession
import uniffi.lumus_core.VoiceText
import uniffi.lumus_core.voiceDownload
import uniffi.lumus_core.voiceReady

// A cancelled request can still be unpacking into the shared model directory.
private val voiceDownloadLock = Mutex()
private const val MIC_ERROR = "Không mở được micro. Hãy thử lại."

internal fun UiState.voiceNames() = (todaySubjects + subjects?.subjects.orEmpty().filterNot { it.ended }.map { it.name } +
    agenda?.items.orEmpty().map { it.course }).filter { it.isNotBlank() }.distinct().take(40)

private suspend fun record(names: List<String>, listening: () -> Boolean, onPartial: (String) -> Unit): String =
    withContext(Dispatchers.IO) {
        VoiceSession().use { session ->
            coroutineScope {
                val channel = AudioFormat.CHANNEL_IN_MONO
                val format = AudioFormat.ENCODING_PCM_16BIT
                val pcm = ByteArray(1280) // 40 ms at 16 kHz
                val size = AudioRecord.getMinBufferSize(16000, channel, format)
                val mic = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, 16000, channel, format,
                    maxOf(size, pcm.size * 4))
                val result = async {
                    session.listen(names, object : VoiceText {
                        override fun heard(text: String) = onPartial(text)
                    })
                }
                try {
                    ensureActive()
                    mic.startRecording()
                    check(mic.recordingState == AudioRecord.RECORDSTATE_RECORDING)
                    while (isActive && listening() && !result.isCompleted) {
                        val count = mic.read(pcm, 0, pcm.size)
                        check(count > 0)
                        session.push(if (count == pcm.size) pcm else pcm.copyOf(count))
                    }
                } finally {
                    session.stop()
                    mic.release()
                }
                result.await()
            }
        }
    }

private enum class VoicePhase { Idle, Confirm, Downloading, Listening, Finishing, Error, DownloadError, Settings }

internal class VoiceInput(val listening: Boolean, private val stop: () -> Unit, val toggle: () -> Unit) {
    fun cancel() = stop()

    val button: @Composable () -> Unit = {
        IconButton(onClick = toggle) {
            if (listening) StopIcon()
            else Icon(icon("mic"), "Nhập bằng giọng nói", Modifier.size(22.dp), tint = lumus.blue)
        }
    }
}

@Composable
internal fun rememberVoice(ui: UiState, active: Boolean, onDone: (String) -> Unit = {}, onText: (String) -> Unit): VoiceInput? {
    val context = LocalContext.current
    val activity = LocalActivity.current
    if (!active || !remember { context.packageManager.hasSystemFeature(PackageManager.FEATURE_MICROPHONE) }) return null
    val scope = rememberCoroutineScope()
    var job by remember { mutableStateOf<Job?>(null) }
    var phase by remember { mutableStateOf(VoicePhase.Idle) }
    var progress by remember { mutableFloatStateOf(0f) }
    var error by remember { mutableStateOf("") }

    fun cancel() {
        job?.cancel()
        phase = VoicePhase.Idle
    }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { cancel() }

    fun start(download: Boolean = false) {
        cancel()
        job = scope.launch {
            try {
                if (download) {
                    progress = 0f
                    phase = VoicePhase.Downloading
                    withContext(Dispatchers.IO) {
                        voiceDownloadLock.withLock {
                            if (!voiceReady()) voiceDownload(object : VoiceProgress {
                                override fun progress(fraction: Float): Boolean {
                                    if (isActive) progress = fraction
                                    return isActive
                                }
                            })
                        }
                    }
                } else if (!withContext(Dispatchers.IO) { voiceReady() }) {
                    phase = VoicePhase.Confirm
                    return@launch
                }
                phase = VoicePhase.Listening
                val text = record(ui.voiceNames(), { phase == VoicePhase.Listening }) { partial ->
                    launch { if (phase == VoicePhase.Listening) onText(partial) }
                }
                onText(text)
                phase = VoicePhase.Idle
                if (text.isNotBlank()) onDone(text)
            } catch (e: Exception) {
                ensureActive()
                error = if (e is LumusException) e.message.orEmpty() else MIC_ERROR
                phase = when {
                    phase == VoicePhase.Finishing || error.isEmpty() -> VoicePhase.Idle
                    phase == VoicePhase.Downloading -> VoicePhase.DownloadError
                    else -> VoicePhase.Error
                }
            }
        }
    }

    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) start()
        else if (activity?.shouldShowRequestPermissionRationale(RECORD_AUDIO) != true) phase = VoicePhase.Settings
    }
    fun request() {
        if (context.checkSelfPermission(RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) start()
        else permission.launch(RECORD_AUDIO)
    }

    val loading = phase == VoicePhase.Downloading
    val settings = phase == VoicePhase.Settings
    val download = loading || phase == VoicePhase.Confirm || phase == VoicePhase.DownloadError
    if (download || settings || phase == VoicePhase.Error) {
        AlertDialog(
            onDismissRequest = ::cancel,
            containerColor = MaterialTheme.colorScheme.surface,
            title = { Text(if (download) "Tải bộ nghe tiếng Việt" else "Nhập bằng giọng nói") },
            text = {
                when (phase) {
                    VoicePhase.Downloading -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Đã tải ${(progress * 100).toInt()}%")
                        LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
                    }
                    VoicePhase.Settings -> Text("Trong Cài đặt, vào Quyền rồi cho phép Lumus dùng micro.")
                    VoicePhase.Error, VoicePhase.DownloadError -> Text(error, color = MaterialTheme.colorScheme.error)
                    else -> Text("Nặng 37 MB, chỉ tải một lần. Lumus nghe và chép chữ ngay trên máy, không gửi giọng nói đi đâu.")
                }
            },
            confirmButton = {
                when (phase) {
                    VoicePhase.Settings -> LButton("Mở cài đặt", {
                        cancel()
                        context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}")))
                    })
                    VoicePhase.Error -> LButton("Thử lại", ::request)
                    VoicePhase.DownloadError -> LButton("Thử lại", { start(download = true) })
                    VoicePhase.Confirm -> LButton("Tải", { start(download = true) })
                    else -> Unit
                }
            },
            dismissButton = { LButton(if (loading) "Huỷ" else "Để sau", ::cancel, kind = Kind.Quiet) },
        )
    }
    val listening = phase == VoicePhase.Listening
    return VoiceInput(listening, ::cancel) { if (listening) phase = VoicePhase.Finishing else request() }
}

@Composable
private fun StopIcon() {
    val colors = MaterialTheme.colorScheme
    // Only the drawn circle breathes; a changing layout size would make the square tremble.
    val radius = if (LocalReducedMotion.current) remember { mutableFloatStateOf(18f) } else
        rememberInfiniteTransition().animateFloat(17f, 19.5f, infiniteRepeatable(tween(850), RepeatMode.Reverse))
    Box(Modifier.size(40.dp).drawBehind { drawCircle(colors.primary, radius.value.dp.toPx()) }
        .semantics { contentDescription = "Dừng nghe" }, contentAlignment = Alignment.Center) {
        Box(Modifier.size(12.dp).background(colors.onPrimary, RoundedCornerShape(3.dp)))
    }
}
