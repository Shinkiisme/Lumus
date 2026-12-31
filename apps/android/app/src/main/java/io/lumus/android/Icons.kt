package io.lumus.android

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

// The desktop's stroke icons (apps/desktop/src/icons.rs), drawn the same way: 24×24, width 1.8, round ends.
private val paths = mapOf(
    "dom" to "M12 7.5c-3.6 0-5.6 3-5.6 6.3 0 3.6 2.4 5.4 5.6 5.4s5.6-1.8 5.6-5.4c0-3.3-2-6.3-5.6-6.3M10 7.8 8.2 4.4M14 7.8l1.8-3.4M9.8 13.4v.01M14.2 13.6v.01",
    "sun" to "M12 7.6a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 0 0 0-8.8M12 2.6v1.7M12 19.7v1.7M2.6 12h1.7M19.7 12h1.7M5.4 5.4l1.2 1.2M17.4 17.4l1.2 1.2M18.6 5.4l-1.2 1.2M6.6 17.4l-1.2 1.2",
    "moon" to "M20.9 13.4A9 9 0 0 1 10.6 3.1a9 9 0 1 0 10.3 10.3Z",
    "filter" to "M3 5h18M6 12h12M10 19h4",
    "layers" to "m12 3 9 5-9 5-9-5ZM3 12.5l9 5 9-5M3 17l9 5 9-5",
    "today" to "M4 5h16v16H4zM4 10h16M8 3v4m8-4v4M10.5 15.5a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0",
    "hourglass" to "M6 2h12M6 22h12M7 2v4a5 5 0 0 0 10 0V2M7 22v-4a5 5 0 0 1 10 0v4",
    "book" to "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
    "exam" to "M9 3h6v3H9zM9 4.5H6a1 1 0 0 0-1 1V21a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5.5a1 1 0 0 0-1-1h-3M9 11h6M9 15h6M9 19h3",
    "news" to "M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-2 2Zm0 0a2 2 0 0 1-2-2v-9c0-1.1.9-2 2-2h2M18 14h-8M15 18h-5M10 6h8v4h-8V6Z",
    "gear" to "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    "bell" to "M6 9a6 6 0 0 1 12 0c0 6 3 8 3 8H3s3-2 3-8M10 21h4",
    "assistant" to "M12 5.9a7.55 7.55 0 0 1 0 15.1H6.2a1.75 1.75 0 0 1-1.75-1.75v-5.8A7.55 7.55 0 0 1 12 5.9ZM9.7 6.2Q9.3 3.6 7.2 2.7M14.3 6.2Q14.7 3.6 16.8 2.7M9.3 12.4v1M14.7 12.4v1M11 16.3h2",
    "scan" to "M3 8V5a2 2 0 0 1 2-2h3m8 0h3a2 2 0 0 1 2 2v3m0 8v3a2 2 0 0 1-2 2h-3m-8 0H5a2 2 0 0 1-2-2v-3M3 12h18",
    "mic" to "M12 3a3 3 0 0 1 3 3v5a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3ZM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M9 21h6",
    "send" to "M12 19V5M6 11l6-6 6 6",
    "search" to "M17 17l5 5 M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0",
    "bookmark" to "M6 4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v17l-6-4-6 4z",
    "plus" to "M5 12h14M12 5v14",
    "left" to "m15 6-6 6 6 6",
    "right" to "m9 6 6 6-6 6",
    "down" to "m6 9 6 6 6-6",
    "open" to "M6 18 18 6M6 6h12v12",
    "clock" to "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2",
    "alert" to "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6m0 3v.1",
    "trash" to "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    "close" to "M6 6l12 12M18 6 6 18",
    "tick" to "M5 12.5 10 17.5 19 7",
    "undo" to "M9 4L3 10l6 6M4 10h11a5 5 0 0 1 0 10h-3",
    "done" to "M21 12a9 9 0 1 1-9-9q3 0 5 1M8 11l4 4 10-10",
    "user" to "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
    "cap" to "m2 9 10-5 10 5-10 5ZM6 11.5V16c3 3 9 3 12 0v-4.5M22 9v6",
    "wallet" to "M19 7V5a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1M3 6v12a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4",
    "file" to "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7ZM14 2v4a2 2 0 0 0 2 2h4M8 13h8M8 17h8M8 9h2",
    "ticket" to "M2 9a3 3 0 0 1 0 6v2a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-2a3 3 0 0 1 0-6V7a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2ZM13 5v2m0 4v2m0 4v2",
    "briefcase" to "M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16M4 6h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z",
    // Lucide "download", "eye-off", "eye", "shield", "message" (ISC).
    "download" to "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
    "eye-off" to "M10.73 5.08a10.74 10.74 0 0 1 11.2 6.57 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-1.44 2.49M14.08 14.16a3 3 0 0 1-4.24-4.24M17.48 17.5a10.75 10.75 0 0 1-15.42-5.15 1 1 0 0 1 0-.7 10.75 10.75 0 0 1 4.45-5.14M2 2l20 20",
    "eye" to "M2.06 12.35a1 1 0 0 1 0-.7 10.75 10.75 0 0 1 19.88 0 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-19.88 0M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    "shield" to "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z",
    "message" to "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z",
    "type" to "M4 7V4h16v3M9 20h6M12 4v16",
    // Three dots, drawn as zero-length strokes so they stay round at any size.
    "more" to "M12 5h.01M12 12h.01M12 19h.01",
)

private val widths = mapOf("left" to 2.2f, "right" to 2.2f, "down" to 2.2f, "more" to 3f)

private val cache = mutableMapOf<String, ImageVector>()

/** A stroke icon; [filled] also paints its inside, for a turned-on bookmark. */
fun icon(name: String, filled: Boolean = false, width: Float? = null): ImageVector = cache.getOrPut("$name $filled $width") {
    ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
        .addPath(
            pathData = addPathNodes(paths.getValue(name)),
            fill = if (filled) SolidColor(Color.Black) else null,
            stroke = SolidColor(Color.Black),
            strokeLineWidth = width ?: widths[name] ?: 1.8f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
        .build()
}

/** The open tab's icon is drawn a little heavier. */
fun tabIcon(tab: Tab, open: Boolean = false): ImageVector = icon(
    when (tab) {
        Tab.TODAY -> "sun"
        Tab.DEADLINES -> "hourglass"
        Tab.SUBJECTS -> "book"
        Tab.CALENDAR -> "today"
        Tab.NEWS -> "news"
    },
    width = if (open) 2.1f else null,
)
