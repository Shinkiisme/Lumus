package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Test

class TextScaleTest {
    @Test
    fun parseHandlesMissingUnknownAndWhitespaceValues() {
        assertEquals(TextScale.Normal, TextScale.parse(null))
        assertEquals(TextScale.Normal, TextScale.parse(""))
        assertEquals(TextScale.Normal, TextScale.parse("unknown"))
        assertEquals(TextScale.Small, TextScale.parse("small"))
        assertEquals(TextScale.Large, TextScale.parse(" LARGE "))
        assertEquals(TextScale.ExtraLarge, TextScale.parse("extralarge"))
    }

    @Test
    fun factorsAreAscendingAndMatchLabels() {
        assertEquals(listOf(0.90f, 1.00f, 1.10f, 1.25f), TextScale.entries.map { it.factor })
    }

    @Test
    fun scaledFontScaleMultipliesAndClamps() {
        assertEquals(1.00f, scaledFontScale(1.0f, TextScale.Normal), 0.001f)
        assertEquals(1.25f, scaledFontScale(1.0f, TextScale.ExtraLarge), 0.001f)
        assertEquals(1.375f, scaledFontScale(1.25f, TextScale.Large), 0.001f)
        assertEquals(0.75f, scaledFontScale(0.7f, TextScale.Small), 0.001f)
        assertEquals(2.5f, scaledFontScale(2.2f, TextScale.ExtraLarge), 0.001f)
    }
}
