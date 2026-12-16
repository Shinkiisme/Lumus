package io.lumus.android

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.AlertMode
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineHint
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.ExamBook
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.LoginRequest
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.NewsBook
import uniffi.lumus_core.NewsReminder
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.StatusRequest
import uniffi.lumus_core.StudiesInfo
import uniffi.lumus_core.SubjectDetail
import uniffi.lumus_core.SubjectInfo
import uniffi.lumus_core.SubjectList
import uniffi.lumus_core.subjectDetail
import uniffi.lumus_core.subjectDownload
import uniffi.lumus_core.subjectRemove
import uniffi.lumus_core.subjects
import uniffi.lumus_core.alertPreset
import uniffi.lumus_core.alertSettings
import uniffi.lumus_core.beginLogin
import uniffi.lumus_core.cachedDeadlines
import uniffi.lumus_core.deadlines
import uniffi.lumus_core.examChoose
import uniffi.lumus_core.examReset
import uniffi.lumus_core.examRestore
import uniffi.lumus_core.examTime
import uniffi.lumus_core.exams
import uniffi.lumus_core.faculties
import uniffi.lumus_core.finishLogin
import uniffi.lumus_core.logout
import uniffi.lumus_core.news
import uniffi.lumus_core.newsBookmark
import uniffi.lumus_core.newsIgnore
import uniffi.lumus_core.newsMore
import uniffi.lumus_core.newsReminder
import uniffi.lumus_core.newsScan
import uniffi.lumus_core.newsScanProgress
import uniffi.lumus_core.notices
import uniffi.lumus_core.personalDelete
import uniffi.lumus_core.personalDone
import uniffi.lumus_core.personalSave
import uniffi.lumus_core.personalTasks
import uniffi.lumus_core.saveAlertSettings
import uniffi.lumus_core.saveStudies
import uniffi.lumus_core.sites
import uniffi.lumus_core.statuses
import uniffi.lumus_core.studies

sealed interface Screen {
    data object Setup : Screen
    data object Home : Screen
    data object Notices : Screen
    data object Settings : Screen
    data object Alerts : Screen
    data class Detail(val item: Deadline) : Screen
    data class Login(val site: SiteInfo, val request: LoginRequest) : Screen
    data class Task(val task: PersonalTask, val reminder: NewsReminder? = null) : Screen
    data class Subject(val info: SubjectInfo) : Screen
}

enum class Tab(val label: String) {
    TODAY("Hôm nay"),
    DEADLINES("Deadline"),
    SUBJECTS("Môn học"),
    EXAMS("Lịch thi"),
    NEWS("Tin trường"),
}

/** Reading a news post's attachments for "Nhắc tôi". */
data class Scan(
    val link: String,
    val progress: String? = null,
    val hints: List<DeadlineHint> = emptyList(),
    val notice: String? = null,
)

enum class NewsFilter(val label: String) { FOR_YOU("Dành cho bạn"), ALL("Tất cả"), SAVED("Đã lưu") }

data class UiState(
    val screen: Screen = Screen.Home,
    val tab: Tab = Tab.TODAY,
    val studies: StudiesInfo? = null,
    val faculties: List<FacultyInfo> = emptyList(),
    val sites: List<SiteInfo> = emptyList(),
    val agenda: Deadlines? = null,
    val personal: List<PersonalTask> = emptyList(),
    val notices: List<NoticeInfo> = emptyList(),
    val exams: ExamBook? = null,
    val news: NewsBook? = null,
    val newsQuery: String = "",
    val newsFilter: NewsFilter = NewsFilter.FOR_YOU,
    val newsTopic: String? = null,
    val alerts: AlertSettings? = null,
    val scan: Scan? = null,
    val subjects: SubjectList? = null,
    // The term shown on Môn học; null is the current one, "" the courses that do not say.
    val subjectTerm: String? = null,
    val subject: SubjectDetail? = null,
    val subjectsLoading: Boolean = false,
    val subjectLoading: Boolean = false,
    val downloading: UInt? = null,
    val loading: Boolean = false,
    val examsLoading: Boolean = false,
    val newsLoading: Boolean = false,
    val message: String? = null,
)

fun blankTask(due: String = ""): PersonalTask = PersonalTask(0uL, "", "", due, "", false, "", "")

class LumusModel : ViewModel() {
    private val state = MutableStateFlow(UiState())
    val ui: StateFlow<UiState> = state
    // A notification can arrive before the first list is loaded.
    private var opening: String? = null
    private val back = ArrayDeque<Screen>()
    private var newsJob: Job? = null

    init {
        viewModelScope.launch {
            val (s, f, cached) = io { Triple(studies(), faculties(), cachedDeadlines()) }
            // Keep a screen a notification already opened; only an unfinished setup takes over.
            state.update { it.copy(studies = s, faculties = f, agenda = cached, screen = if (s.ready) it.screen else Screen.Setup) }
            loadNotices()
            loadPersonal()
            if (s.ready) {
                refresh()
                loadExams(false)
            }
        }
    }

    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }

    private fun fail(e: Exception) {
        state.update { it.copy(loading = false, message = e.message ?: "Đã xảy ra lỗi.") }
    }

    private fun say(text: String) = state.update { it.copy(message = text) }

    fun dismissMessage() = state.update { it.copy(message = null) }

    fun notify(text: String) = say(text)

    fun go(screen: Screen) {
        back.addLast(state.value.screen)
        state.update { it.copy(screen = screen) }
        when (screen) {
            Screen.Notices -> viewModelScope.launch { loadNotices() }
            Screen.Alerts -> loadAlerts()
            else -> Unit
        }
    }

    /** Returns false when there is nothing to go back to, so the activity can close. */
    fun goBack(): Boolean {
        val previous = back.removeLastOrNull() ?: return false
        state.update { it.copy(screen = previous) }
        return true
    }

    fun selectTab(tab: Tab) {
        state.update { it.copy(tab = tab) }
        val s = state.value
        if (tab == Tab.EXAMS && s.exams == null && !s.examsLoading) loadExams(false)
        if (tab == Tab.NEWS && s.news == null && !s.newsLoading) loadNews(false)
        if (tab == Tab.SUBJECTS && s.subjects == null && !s.subjectsLoading) loadSubjects(true)
    }

    private suspend fun loadNotices() {
        val list = io { notices() }
        state.update { it.copy(notices = list) }
    }

    fun saveChoice(faculty: String, major: String?, program: String?) = viewModelScope.launch {
        try {
            val s = io {
                saveStudies(faculty, major, program)
                studies()
            }
            back.clear()
            state.update { it.copy(studies = s, screen = if (s.ready) Screen.Home else Screen.Setup, exams = null, news = null) }
            if (s.ready) {
                refresh()
                loadExams(false)
            } else {
                say("Chọn chương trình đào tạo để biết trang Courses của bạn.")
            }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun refresh() = viewModelScope.launch {
        state.update { it.copy(loading = true) }
        try {
            val list = io { sites() }
            state.update { it.copy(sites = list) }
            loadPersonal()
            if (list.none { it.signedIn }) {
                state.update { it.copy(loading = false) }
                return@launch
            }
            val loaded = io { deadlines() }
            val failed = loaded.failures.joinToString("\n") { f ->
                "${list.firstOrNull { it.key == f.site }?.name ?: f.site}: ${f.message}"
            }
            state.update { it.copy(agenda = loaded, loading = false, message = failed.ifEmpty { null }) }
            reopen()
            checkStatuses()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Submission states cost one request per item, so ask for the nearest ones only.
    private suspend fun checkStatuses() {
        val agenda = state.value.agenda ?: return
        val now = System.currentTimeMillis() / 1000
        for ((site, items) in unchecked(agenda.items, now)) {
            val updates = try {
                io { statuses(site, items.map { StatusRequest(it.id, it.team) }) }
            } catch (e: LumusException) {
                continue
            }
            val byId = updates.associate { it.id to it.status }
            state.update { s ->
                val current = s.agenda ?: return@update s
                s.copy(
                    agenda = current.copy(
                        items = current.items.map { d ->
                            if (d.site == site) byId[d.id]?.let { d.copy(status = it) } ?: d else d
                        },
                    ),
                )
            }
        }
    }

    fun startLogin(site: SiteInfo) = viewModelScope.launch {
        try {
            val request = io { beginLogin(site.key) }
            go(Screen.Login(site, request))
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun finishLogin(site: SiteInfo, request: LoginRequest, uri: String) = viewModelScope.launch {
        state.update { it.copy(loading = true) }
        try {
            io { finishLogin(site.key, uri, request.expected) }
            goBack()
            say("Đã đăng nhập Courses ${site.name}.")
            refresh()
            loadExams(true)
        } catch (e: LumusException) {
            goBack()
            fail(e)
        }
    }

    fun signOut(site: SiteInfo) = viewModelScope.launch {
        try {
            io { logout(site.key) }
            refresh()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    /** Shows the deadline a notification points at, or the notice list when it names none. */
    fun open(link: String) {
        val item = state.value.agenda?.items?.firstOrNull { it.page == link && link.isNotEmpty() }
        if (item != null) {
            go(Screen.Detail(item))
            return
        }
        // The item may be newer than the saved list: show the notices, then the item once loaded.
        opening = link.ifEmpty { null }
        go(Screen.Notices)
    }

    private fun reopen() {
        val link = opening ?: return
        opening = null
        state.value.agenda?.items?.firstOrNull { it.page == link }?.let { go(Screen.Detail(it)) }
    }

    // Exams

    fun loadExams(refresh: Boolean) = viewModelScope.launch {
        state.update { it.copy(examsLoading = true) }
        try {
            val book = io { exams(refresh) }
            state.update { it.copy(exams = book, examsLoading = false) }
        } catch (e: LumusException) {
            state.update { it.copy(examsLoading = false) }
            fail(e)
        }
    }

    private fun examChange(change: () -> Unit) = viewModelScope.launch {
        try {
            val book = io {
                change()
                exams(false)
            }
            state.update { it.copy(exams = book) }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun chooseExam(key: String, value: String) = examChange { examChoose(key, value) }
    fun resetExam(key: String) = examChange { examReset(key) }
    fun restoreExam(key: String) = examChange { examRestore(key) }

    /** Saves an own exam time; false when the text is not hh:mm dd/mm/yyyy. */
    suspend fun setExamTime(key: String, input: String): Boolean = try {
        val ok = io { examTime(key, input) }
        if (ok) state.update { it.copy(exams = io { exams(false) }) }
        ok
    } catch (e: LumusException) {
        fail(e)
        false
    }

    // News

    fun loadNews(refresh: Boolean) {
        newsJob?.cancel()
        newsJob = viewModelScope.launch {
            state.update { it.copy(newsLoading = true) }
            var book = io { news(refresh, state.value.newsQuery) }
            state.update { it.copy(news = book) }
            // The first pages arrive one by one, as on the desktop.
            while (book.pages in 1u until book.initial && !book.end && book.error == null) {
                book = io { newsMore(state.value.newsQuery) }
                state.update { it.copy(news = book) }
            }
            state.update { it.copy(newsLoading = false) }
        }
    }

    fun moreNews() = viewModelScope.launch {
        if (state.value.newsLoading) return@launch
        state.update { it.copy(newsLoading = true) }
        val book = io { newsMore(state.value.newsQuery) }
        state.update { it.copy(news = book, newsLoading = false) }
    }

    fun searchNews(query: String) {
        state.update { it.copy(newsQuery = query) }
        // Filtering reads the kept posts only; the feed is downloaded once per refresh.
        viewModelScope.launch {
            val book = io { news(false, query) }
            if (state.value.newsQuery == query) state.update { it.copy(news = book) }
        }
    }

    fun filterNews(filter: NewsFilter) = state.update { it.copy(newsFilter = filter) }
    fun topicNews(topic: String?) = state.update { it.copy(newsTopic = topic) }

    private fun newsChange(change: () -> Unit) = viewModelScope.launch {
        try {
            val book = io {
                change()
                news(false, state.value.newsQuery)
            }
            state.update { it.copy(news = book) }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun bookmark(link: String) = newsChange { newsBookmark(link) }
    fun ignore(link: String) = newsChange { newsIgnore(link) }

    fun remind(link: String) = viewModelScope.launch {
        try {
            val r = io { newsReminder(link) }
            // One open date is picked for the student; a missing time is left for them, as on the desktop.
            val first = r.hints.filter { !it.expired }.singleOrNull()
            val due = first?.let { "${it.time} ${it.date}".trim() }.orEmpty()
            state.update { it.copy(scan = null) }
            go(Screen.Task(blankTask(due).copy(title = r.title, source = r.link, topic = r.title), r))
            // The article names no date: read its PDF attachments, with OCR for scans.
            if (r.hints.isEmpty()) scanAttachments(link)
        } catch (e: LumusException) {
            fail(e)
        }
    }

    private suspend fun scanAttachments(link: String) = coroutineScope {
        state.update { it.copy(scan = Scan(link, "Đang kiểm tra tệp đính kèm…")) }
        val poll = launch {
            while (true) {
                delay(400)
                val text = io { newsScanProgress() }
                state.update { s -> s.copy(scan = s.scan?.takeIf { it.link == link }?.copy(progress = text)) }
            }
        }
        val result = io { newsScan(link) }
        poll.cancel()
        state.update { s ->
            s.copy(scan = s.scan?.takeIf { it.link == link }?.copy(progress = null, hints = result.hints, notice = result.notice))
        }
    }

    // Personal tasks

    private suspend fun loadPersonal() {
        try {
            val list = io { personalTasks() }
            state.update { it.copy(personal = list) }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun newTask() {
        val due = java.time.LocalDate.now().format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy"))
        go(Screen.Task(blankTask("23:59 $due")))
    }

    fun editTask(id: ULong) {
        state.value.personal.firstOrNull { it.id == id }?.let { go(Screen.Task(it)) }
    }

    suspend fun saveTask(task: PersonalTask): Boolean = try {
        io { personalSave(task) }
        loadPersonal()
        goBack()
        true
    } catch (e: LumusException) {
        fail(e)
        false
    }

    fun deleteTask(id: ULong) = viewModelScope.launch {
        try {
            io { personalDelete(id) }
            loadPersonal()
            goBack()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun setDone(id: ULong, done: Boolean) = viewModelScope.launch {
        try {
            io { personalDone(id, done) }
            loadPersonal()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Notification settings

    private fun loadAlerts() = viewModelScope.launch {
        try {
            val s = io { alertSettings() }
            state.update { it.copy(alerts = s) }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    /** Saves at once, as the desktop does. The background check reads the interval each run. */
    fun saveAlerts(s: AlertSettings) = viewModelScope.launch {
        state.update { it.copy(alerts = s) }
        try {
            io { saveAlertSettings(s) }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun preset(mode: AlertMode) = viewModelScope.launch {
        val current = state.value.alerts ?: return@launch
        try {
            saveAlerts(io { alertPreset(current, mode) })
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Courses

    fun loadSubjects(online: Boolean) = viewModelScope.launch {
        state.update { it.copy(subjectsLoading = true) }
        try {
            val list = io { subjects(online) }
            state.update { it.copy(subjects = list, subjectsLoading = false) }
        } catch (e: LumusException) {
            state.update { it.copy(subjectsLoading = false) }
            fail(e)
        }
    }

    fun chooseTerm(term: String?) = state.update { it.copy(subjectTerm = term) }

    fun openSubject(info: SubjectInfo) {
        state.update { it.copy(subject = null, subjectLoading = true) }
        go(Screen.Subject(info))
        viewModelScope.launch {
            try {
                val detail = io { subjectDetail(info.id) }
                state.update { it.copy(subject = detail, subjectLoading = false) }
            } catch (e: LumusException) {
                state.update { it.copy(subjectLoading = false) }
                fail(e)
            }
        }
    }

    /** Downloads a document unless it is already on the phone, then hands back its path. */
    fun download(index: UInt, open: (String) -> Unit) = viewModelScope.launch {
        if (state.value.downloading != null) return@launch
        state.update { it.copy(downloading = index) }
        try {
            val detail = io { subjectDownload(index) }
            state.update { it.copy(subject = detail, downloading = null) }
            detail.docs.firstOrNull { it.index == index }?.path?.let(open)
        } catch (e: LumusException) {
            state.update { it.copy(downloading = null) }
            fail(e)
        }
    }

    fun removeDoc(index: UInt) = viewModelScope.launch {
        try {
            val detail = io { subjectRemove(index) }
            state.update { it.copy(subject = detail) }
        } catch (e: LumusException) {
            fail(e)
        }
    }
}
