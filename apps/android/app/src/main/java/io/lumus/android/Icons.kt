package io.lumus.android

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

// The desktop's stroke icons (apps/desktop/src/icons.rs), drawn the same way: 24×24, width 2, round ends.
private val paths = mapOf(
    "today" to "M4 5h16v16H4zM4 10h16M8 3v4m8-4v4M10.5 15.5a1.5 1.5 0 1 0 3 0 1.5 1.5 0 1 0-3 0",
    "hourglass" to "M6 2h12M6 22h12M7 2v4a5 5 0 0 0 10 0V2M7 22v-4a5 5 0 0 1 10 0v4",
    "book" to "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
    "exam" to "M9 3h6v3H9zM9 4.5H6a1 1 0 0 0-1 1V21a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5.5a1 1 0 0 0-1-1h-3M9 11h6M9 15h6M9 19h3",
    "news" to "M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-2 2Zm0 0a2 2 0 0 1-2-2v-9c0-1.1.9-2 2-2h2M18 14h-8M15 18h-5M10 6h8v4h-8V6Z",
)

private val cache = mutableMapOf<String, ImageVector>()

fun icon(name: String): ImageVector = cache.getOrPut(name) {
    ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
        .addPath(
            pathData = addPathNodes(paths.getValue(name)),
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 2f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        )
        .build()
}

fun tabIcon(tab: Tab): ImageVector = icon(
    when (tab) {
        Tab.TODAY -> "today"
        Tab.DEADLINES -> "hourglass"
        Tab.SUBJECTS -> "book"
        Tab.EXAMS -> "exam"
        Tab.NEWS -> "news"
    },
)
