package io.lumus.android

import uniffi.lumus_core.CardChange
import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.CommandCard
import uniffi.lumus_core.EditForm
import uniffi.lumus_core.EditKind
import uniffi.lumus_core.SampleData
import uniffi.lumus_core.SchoolTime

// Made-up forms and cards for the debug captures; nothing here reaches the core.

internal fun sampleNotice(): List<ChangeInfo> {
    val lines = listOf("Thứ Tư, 30 tháng 12: Hệ điều hành, Lập trình nâng cao", "Thứ Bảy, 2 tháng 1: Trí tuệ nhân tạo")
    return listOf("Hệ điều hành", "Lập trình nâng cao", "Trí tuệ nhân tạo").mapIndexed { index, name ->
        ChangeInfo("off-$index", "$name\nNghỉ học", "Sinh viên được nghỉ học từ ngày 30/12/2026 đến hết ngày 03/01/2027.",
            "", false, false, "", notice = "new-year", title = "Nghỉ 3 buổi", lines = lines)
    }
}

internal fun sampleForm(scene: String, data: SampleData): EditForm {
    val day = java.time.LocalDate.now().plusDays(3)
    val school = SchoolTime(day.minusDays(1).atTime(9, 30).atZone(java.time.ZoneId.systemDefault()).toEpochSecond(), "F102")
    val lesson = EditForm(
        id = "l:sample", kind = EditKind.LESSON, name = "Cơ sở dữ liệu", about = "", day = day.toString(),
        start = "13:00", end = "15:30", room = "E204", lasting = false, repeats = true, off = false,
        school = school, moved = false, before = null,
    )
    return when (scene) {
        "command-card" -> lesson.copy(name = "Kỹ năng mềm", day = day.plusDays(1).toString(), room = "E202", school = null)
        "edit-lesson" -> lesson.copy(name = "Mạng máy tính", day = day.minusDays(2).toString(),
            start = "07:30", end = "10:00", room = "B11", school = null)
        "edit-exam" -> lesson.copy(id = "x:sample", kind = EditKind.EXAM, about = "Cuối kỳ", end = "", repeats = false, moved = true)
        "edit-deadline" -> data.deadlines.items.first().let {
            lesson.copy(id = it.completionKey(), kind = EditKind.DEADLINE, name = it.title, about = it.course,
                start = "20:00", end = "", room = "", repeats = false, school = null, before = 180u)
        }
        else -> lesson
    }
}

internal fun sampleChat(chat: LumusChat, scene: String) {
    val sentence = "dời Kỹ năng mềm sang thứ sáu 1 giờ chiều"
    chat.send(sentence)
    val card = CommandCard(
        title = "Dời buổi học", about = "Kỹ năng mềm",
        changes = listOf(CardChange("Ngày", "Hôm nay, 28/12", "Thứ Sáu, 01/01"), CardChange("Giờ", "12:40 đến 15:10", "13:00 đến 15:30")),
        warning = "", question = "", choices = emptyList(),
        form = sampleForm("command-card", uniffi.lumus_core.sampleData()), ready = true,
    )
    when (scene) {
        "command-card" -> chat.show(card, sentence)
        "command-ask" -> chat.show(card.copy(
            warning = "", question = "Bạn muốn dời buổi nào?", ready = false,
            changes = listOf(CardChange("Ngày", "", "Thứ Sáu, 01/01")),
            choices = listOf("Thứ Hai 28/12", "Thứ Hai 04/01"),
        ), sentence)
        else -> {
            chat.settle("Đã đổi Kỹ năng mềm", sentence)
            chat.turns.last().saved = 0 // so the line offers Hoàn tác, as after a real yes
        }
    }
}
