package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LogoRevealTest {
    @Test fun stageStartsHiddenAndSettlesComplete() {
        val start = logoStage(0f)
        assertEquals(0f, start.badgeAlpha, 1e-4f)
        assertEquals(0f, start.left, 1e-4f)
        assertEquals(0f, start.center, 1e-4f)
        assertEquals(0f, start.right, 1e-4f)
        assertEquals(0f, start.base, 1e-4f)
        assertEquals(0f, start.sheen, 1e-4f)
        assertEquals(0f, start.wordmarkAlpha, 1e-4f)

        val end = logoStage(1f)
        assertEquals(1f, end.badgeScale, 1e-4f)
        assertEquals(1f, end.badgeAlpha, 1e-4f)
        assertEquals(1f, end.left, 1e-4f)
        assertEquals(1f, end.center, 1e-4f)
        assertEquals(1f, end.right, 1e-4f)
        assertEquals(1f, end.base, 1e-4f)
        assertEquals(1f, end.sheen, 1e-4f)
        assertEquals(1f, end.wordmarkAlpha, 1e-4f)
        assertEquals(0f, end.wordmarkShift, 1e-4f)
        assertTrue(end.haloAlpha in 0.6f..0.7f)
    }

    @Test fun barsStaggerAndSheenSweepsAfterAssembly() {
        val mid = logoStage(0.30f)
        assertTrue(mid.left > mid.center)
        assertTrue(mid.center > mid.right)
        assertTrue(mid.right > mid.base)
        assertEquals(0f, mid.sheen, 1e-4f)

        val sweeping = logoStage(0.70f)
        assertEquals(1f, sweeping.left, 1e-4f)
        assertEquals(1f, sweeping.center, 1e-4f)
        assertEquals(1f, sweeping.right, 1e-4f)
        assertEquals(1f, sweeping.base, 1e-4f)
        assertTrue(sweeping.sheen in 0.1f..0.9f)
        assertTrue(sweeping.wordmarkAlpha > 0.9f)
    }

    @Test fun splashOverlayHoldsFullOpacityThenFadesAndScales() {
        assertEquals(1f, splashOverlayAlpha(0L), 1e-4f)
        assertEquals(1f, splashOverlayScale(0L), 1e-4f)
        val fadeStart = SPLASH_ASSEMBLY_MS + SPLASH_HOLD_MS
        assertEquals(1f, splashOverlayAlpha(fadeStart), 1e-4f)
        assertEquals(1f, splashOverlayScale(fadeStart), 1e-4f)
        val fading = fadeStart + SPLASH_FADE_MS / 2
        assertTrue(splashOverlayAlpha(fading) in 0.05f..0.5f)
        assertTrue(splashOverlayScale(fading) in 1.01f..1.04f)
        assertEquals(0f, splashOverlayAlpha(SPLASH_TOTAL_MS), 1e-4f)
        assertEquals(1.04f, splashOverlayScale(SPLASH_TOTAL_MS), 1e-4f)
    }

    @Test fun coldStartShowsBadgeImmediatelyAndExitHelpersMatch() {
        val coldStart = logoStage(0f, coldStart = true)
        assertEquals(1f, coldStart.badgeAlpha, 1e-4f)
        assertEquals(0.92f, coldStart.badgeScale, 1e-4f)
        assertEquals(0f, coldStart.left, 1e-4f)

        assertEquals(1f, splashExitAlpha(0f), 1e-4f)
        assertEquals(1f, splashExitScale(0f), 1e-4f)
        assertTrue(splashExitAlpha(0.5f) in 0.05f..0.5f)
        assertTrue(splashExitScale(0.5f) in 1.01f..1.04f)
        assertEquals(0f, splashExitAlpha(1f), 1e-4f)
        assertEquals(1.04f, splashExitScale(1f), 1e-4f)
    }
}
