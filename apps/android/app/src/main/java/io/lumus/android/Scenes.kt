package io.lumus.android

import uniffi.lumus_core.CardChange
import uniffi.lumus_core.CommandCard
import uniffi.lumus_core.EditForm
import uniffi.lumus_core.EditKind
import uniffi.lumus_core.SampleData
import uniffi.lumus_core.SchoolTime

// Made-up forms and cards for the debug captures; nothing here reaches the core.

internal fun sampleForm(scene: String, data: SampleData): EditForm {
    val day = java.time.LocalDate.now().plusDays(3)
    val school = SchoolTime(day.minusDays(1).atTime(9, 30).atZone(java.time.ZoneId.systemDefault()).toEpochSecond(), "F102")
    val lesson = EditForm(
        id = "l:sample", kind = EditKind.LESSON, name = "Cơ sở dữ liệu", about = "", day = day.toString(),
        start = "13:00", end = "15:30", room = "E204", lasting = false, repeats = true, off = false,
        school = school, moved = false, before = null,
    )
    return when (scene) {
        "edit-exam" -> lesson.copy(id = "x:sample", kind = EditKind.EXAM, about = "Cuối kỳ", end = "", repeats = false, moved = true)
        "edit-deadline" -> data.deadlines.items.first().let {
            lesson.copy(id = it.completionKey(), kind = EditKind.DEADLINE, name = it.title, about = it.course,
                start = "20:00", end = "", room = "", repeats = false, school = null, before = 180u)
        }
        else -> lesson
    }
}

internal fun sampleChat(chat: LumusChat, scene: String) {
    val sentence = "dời cơ sở dữ liệu qua thứ sáu 1h chiều"
    chat.send(sentence)
    val card = CommandCard(
        title = "Dời buổi học", about = "Cơ sở dữ liệu",
        changes = listOf(CardChange("Ngày", "Thứ Năm, 07/01", "Thứ Sáu, 08/01"), CardChange("Giờ", "09:30 đến 12:00", "13:00 đến 15:30")),
        warning = "Trùng giờ với Giải tích", question = "", choices = emptyList(),
        form = sampleForm("edit-lesson", uniffi.lumus_core.sampleData()), ready = true,
    )
    when (scene) {
        "command-card" -> chat.show(card, sentence)
        "command-ask" -> chat.show(card.copy(
            warning = "", question = "Bạn muốn dời buổi nào?", ready = false,
            changes = listOf(CardChange("Ngày", "", "Thứ Sáu, 08/01")),
            choices = listOf("Thứ Năm 07/01", "Thứ Năm 14/01"),
        ), sentence)
        else -> {
            chat.settle("Đã đổi Cơ sở dữ liệu", sentence)
            chat.turns.last().saved = 0 // so the line offers Hoàn tác, as after a real yes
        }
    }
}
