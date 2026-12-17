package io.lumus.android

import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.ChangeAction
import uniffi.lumus_core.scanChanges
import uniffi.lumus_core.changeAction
import uniffi.lumus_core.subjectSetEnded
import uniffi.lumus_core.schoolPdf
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
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.ExamBook
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.LessonDay
import uniffi.lumus_core.LoginRequest
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.NewsBook
import uniffi.lumus_core.NewsReminder
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.PortalInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.StatusRequest
import uniffi.lumus_core.StudiesInfo
import uniffi.lumus_core.SubjectDetail
import uniffi.lumus_core.SubjectInfo
import uniffi.lumus_core.SubjectList
import uniffi.lumus_core.cachedDeadline
import uniffi.lumus_core.cachedExams
import uniffi.lumus_core.cachedNews
import uniffi.lumus_core.subjectContacts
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
import uniffi.lumus_core.lessons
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
import uniffi.lumus_core.portalInfo
import uniffi.lumus_core.portalPrepare
import uniffi.lumus_core.portalSave
import uniffi.lumus_core.sampleData
import uniffi.lumus_core.sampleLessons
import uniffi.lumus_core.saveAlertSettings
import uniffi.lumus_core.saveStudies
import uniffi.lumus_core.sites
import uniffi.lumus_core.statuses
import uniffi.lumus_core.studies

sealed interface Screen {
    data object Setup : Screen
    data object Home : Screen
    data object Notices : Screen
    data class Reader(val notice: NoticeInfo) : Screen
    data object Settings : Screen
    data object Alerts : Screen
    data object Week : Screen
    data class Detail(val item: Deadline) : Screen
    data class Login(val site: SiteInfo, val request: LoginRequest) : Screen
    data class Task(val task: PersonalTask, val reminder: NewsReminder? = null) : Screen
    data class Subject(val info: SubjectInfo) : Screen
}

enum class PortalPhase {
    Idle, Login, Reading, Saving;

    fun afterMessage(body: String): PortalPhase = when (this) {
        Idle, Saving -> this
        Login, Reading -> when (body) {
            "hide" -> Reading
            "show" -> Login
            else -> Saving
        }
    }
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
    val query: String? = null,
    val studies: StudiesInfo? = null,
    val faculties: List<FacultyInfo> = emptyList(),
    val sites: List<SiteInfo> = emptyList(),
    val agenda: Deadlines? = null,
    val google: GoogleData = GoogleData(),
    val googleBusy: Boolean = false,
    val googleError: String = "",
    val personal: List<PersonalTask> = emptyList(),
    val changes: List<ChangeInfo> = emptyList(),
    val applying: Boolean = false,
    val inbox: Inbox = Inbox(),
    val exams: ExamBook? = null,
    val news: NewsBook? = null,
    val newsQuery: String = "",
    val newsFilter: NewsFilter = NewsFilter.FOR_YOU,
    val newsTopic: String? = null,
    val alerts: AlertSettings? = null,
    val scan: Scan? = null,
    val portal: PortalInfo? = null,
    val portalPhase: PortalPhase = PortalPhase.Idle,
    // Today and tomorrow, for the Today tab.
    val lessonsAhead: List<LessonDay> = emptyList(),
    val month: Boolean = false,
    val selectedDay: java.time.LocalDate? = null,
    val week: List<LessonDay> = emptyList(),
    val subjects: SubjectList? = null,
    // The term shown on Môn học; null is the current one, "" the courses that do not say.
    val subjectTerm: String? = null,
    val subject: SubjectDetail? = null,
    val subjectsLoading: Boolean = false,
    val subjectLoading: Boolean = false,
    val downloading: Pair<String, UInt>? = null,
    val pdfLoading: Boolean = false,
    val loading: Boolean = false,
    val examsLoading: Boolean = false,
    val newsLoading: Boolean = false,
    val message: String? = null,
    // "Thử dữ liệu mẫu": the screens show the core's sample set and nothing is saved, sent or fetched.
    val sample: Boolean = false,
    // The step of the tour being shown, if any.
    val tour: Int? = null,
    val canGoBack: Boolean = false,
)

fun blankTask(due: String = ""): PersonalTask = PersonalTask(0uL, "", "", due, "", false, "", "")

class LumusModel(application: android.app.Application) : androidx.lifecycle.AndroidViewModel(application) {
    private val app = application as LumusApp
    private val state = MutableStateFlow(UiState())
    val ui: StateFlow<UiState> = state
    // A notification can arrive before the first list is loaded.
    private var opening: String? = null
    private val back = ArrayDeque<Screen>()
    private var newsJob: Job? = null
    private var searchJob: Job? = null
    private var catalogJob: Job? = null
    private var subjectJob: Job? = null
    private var refreshJob: Job? = null
    private var examJob: Job? = null

    private val inboxStore = InboxStore(app)
    private val inboxLock = kotlinx.coroutines.sync.Mutex()
    private val changesLock = kotlinx.coroutines.sync.Mutex()

    init {
        viewModelScope.launch {
            val (s, f, cached) = io { Triple(studies(), faculties(), cachedDeadlines()) }
            // Keep a screen a notification already opened; only an unfinished setup takes over.
            state.update { it.copy(studies = s, faculties = f, agenda = cached, screen = if (s.ready) it.screen else if (app.introSeen) Screen.Setup else GuideScreen.Intro) }
            loadNotices()
            readGoogle()
            if (s.ready) {
                if (opening == null && state.value.screen == Screen.Home && !tabChosen) selectTab(app.lastTab)
                refresh()
                loadExams(false)
                syncChanges()
            } else {
                loadPersonal()
                loadLessons()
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
        state.update { it.copy(screen = screen, canGoBack = back.isNotEmpty()) }
        when (screen) {
            Screen.Notices -> if (!sampling) viewModelScope.launch { loadNotices() }
            Screen.Alerts -> loadAlerts()
            else -> Unit
        }
    }

    /** Returns false when there is nothing to go back to, so the activity can close. */
    fun goBack(): Boolean {
        val previous = back.removeLastOrNull() ?: return false
        if (state.value.screen is Screen.Subject) subjectJob?.cancel()
        if (state.value.screen == Screen.Notices) opening = null
        state.update { it.copy(screen = previous, canGoBack = back.isNotEmpty()) }
        return true
    }

    /** Leaves the intro: the first run continues to the setup, a replay returns to Settings. */
    fun finishIntro() {
        app.introSeen = true
        if (!goBack()) state.update { it.copy(screen = Screen.Setup, canGoBack = back.isNotEmpty()) }
    }

    /** Opens a tab from a guide article, dropping the screens in between. */
    fun showTab(tab: Tab) {
        back.clear()
        state.update { it.copy(screen = Screen.Home, canGoBack = false) }
        selectTab(tab)
    }

    private var tabChosen = false
    fun search(query: String?) = state.update { it.copy(query = query) }

    fun selectTab(tab: Tab) {
        tabChosen = true
        if (sampling) {
            state.update { it.copy(tab = tab, query = null) }
            return
        }
        app.lastTab = tab
        state.update { it.copy(tab = tab, query = null) }
        val s = state.value
        if (tab == Tab.EXAMS && s.exams == null && !s.examsLoading) loadExams(false)
        if (tab == Tab.NEWS && s.news == null && !s.newsLoading) loadNews(false)
        if (tab == Tab.SUBJECTS && s.subjects == null && !s.subjectsLoading) loadSubjects(true)
    }

    private suspend fun loadNotices(action: NoticeAction? = null, selection: List<NoticeInfo> = emptyList()): Boolean {
        inboxLock.lock()
        try {
            val inbox = io { inboxStore.update(action, selection) }
            state.update { it.copy(inbox = inbox) }
            return true
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            say("Không cập nhật được hộp thông báo.")
            return false
        } finally { inboxLock.unlock() }
    }

    fun noticeAction(action: NoticeAction, n: NoticeInfo? = null) = viewModelScope.launch {
        if (blocked()) return@launch
        val selection = if (n == null) state.value.inbox.items else listOf(n)
        if (loadNotices(action, selection) && action == NoticeAction.Delete && n != null && state.value.screen == Screen.Reader(n)) goBack()
    }

    fun readNotice(n: NoticeInfo) {
        opening = null
        go(Screen.Reader(n))
        if (sampling) {
            state.update { it.copy(inbox = it.inbox.copy(read = it.inbox.read + n)) }
        } else {
            noticeAction(NoticeAction.Read, n)
        }
    }

    fun saveChoice(faculty: String, major: String?, program: String?) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val s = io {
                saveStudies(faculty, major, program)
                studies()
            }
            back.clear()
            state.update { it.copy(studies = s, screen = if (s.ready) Screen.Home else Screen.Setup, canGoBack = false, exams = null, news = null) }
            if (s.ready) {
                reloadProfile()
                syncChanges()
            } else {
                say("Chọn chương trình đào tạo để biết trang Courses của bạn.")
            }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    private fun reloadProfile() {
        refreshJob?.cancel()
        examJob?.cancel()
        catalogJob?.cancel()
        subjectJob?.cancel()
        state.update {
            it.copy(agenda = null, subjects = null, subject = null, subjectTerm = null,
                subjectsLoading = false, exams = null)
        }
        refresh()
        loadExams(true)
        if (state.value.tab == Tab.SUBJECTS) loadSubjects(true)
    }

    fun refresh() {
        if (sampling) return
        if (refreshJob?.isActive == true) return
        refreshJob = viewModelScope.launch { refreshAgenda() }
    }

    private suspend fun refreshAgenda() {
        state.update { it.copy(loading = true) }
        try {
            val list = io { sites() }
            state.update { it.copy(sites = list) }
            loadPersonal()
            loadLessons()
            if (list.none { it.signedIn }) {
                state.update { it.copy(loading = false, agenda = null) }
                return
            }
            val loaded = io { deadlines() }
            val failed = loaded.failures.joinToString("\n") { f ->
                "${list.firstOrNull { it.key == f.site }?.name ?: f.site}: ${f.message}"
            }
            val previous = state.value.agenda?.items.orEmpty().associateBy { it.site to it.id }
            val display = loaded.copy(items = loaded.items.map { item ->
                val old = previous[item.site to item.id]
                if (item.status == DeadlineStatus.PENDING && old?.due == item.due)
                    item.copy(status = old.status) else item
            })
            state.update { it.copy(agenda = display, loading = false, message = failed.ifEmpty { null }) }
            reopen()
            io { ReminderAlarm.schedule(getApplication()) }
            checkStatuses(loaded)
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Submission states cost one request per item, so ask for the nearest ones only.
    private suspend fun checkStatuses(agenda: Deadlines) = coroutineScope {
        val now = System.currentTimeMillis() / 1000
        for ((site, items) in unchecked(agenda.items, now)) {
            launch {
                val updates = try {
                    io { statuses(site, items.map { StatusRequest(it.id, it.team) }) }
                } catch (e: LumusException) {
                    return@launch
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
    }

    fun startLogin(site: SiteInfo) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val request = io { beginLogin(site.key) }
            go(Screen.Login(site, request))
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun finishLogin(site: SiteInfo, request: LoginRequest, uri: String) = viewModelScope.launch {
        if (blocked()) return@launch
        state.update { it.copy(loading = true) }
        try {
            io { finishLogin(site.key, uri, request.expected) }
            goBack()
            say("Đã đăng nhập Courses ${site.name}.")
            reloadProfile()
        } catch (e: LumusException) {
            goBack()
            fail(e)
        }
    }

    /** The core signed out or wiped this phone: drop what the screens hold, and the alarm for reminders that are gone. */
    suspend fun accountsChanged(wiped: Boolean) {
        if (sampling) return
        io { ReminderAlarm.schedule(app) }
        if (wiped) {
            val (s, sites) = io { studies() to sites() }
            back.clear()
            state.value = UiState(studies = s, faculties = state.value.faculties, sites = sites, screen = Screen.Setup, canGoBack = false)
            loadNotices()
        } else {
            reloadProfile()
        }
        readGoogle()
    }

    fun signOut(site: SiteInfo) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            io { logout(site.key) }
            reloadProfile()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    /** A submission just changed this deadline's state: show it in the list and the open detail. */
    fun submitStatus(d: Deadline, status: DeadlineStatus) = state.update { st ->
        fun upd(x: Deadline) = if (x.site == d.site && x.id == d.id) x.copy(status = status) else x
        val screen = st.screen
        st.copy(
            agenda = st.agenda?.let { a -> a.copy(items = a.items.map(::upd)) },
            screen = if (screen is Screen.Detail) Screen.Detail(upd(screen.item)) else screen,
        )
    }

    /** Shows the deadline a notification points at, or the notice list when it names none. */
    fun open(link: String) {
        val item = state.value.agenda?.items?.firstOrNull { it.page == link && link.isNotEmpty() }
        if (item != null) {
            opening = null
            state.value.inbox.items.filter { it.link == link }.maxByOrNull { it.at }?.let { noticeAction(NoticeAction.Read, it) }
            go(Screen.Detail(item))
            return
        }
        // The item may be newer than the saved list: show the notices, then the item once loaded.
        opening = link.ifEmpty { null }
        go(Screen.Notices)
        if (link.isNotEmpty()) viewModelScope.launch {
            loadNotices()
            val notice = state.value.inbox.items.filter { it.link == link }.maxByOrNull { it.at }
            val cached = io { cachedDeadline(link) }
            if (opening == link && state.value.screen == Screen.Notices && notice != null) {
                if (cached == null) { readNotice(notice); return@launch }
                noticeAction(NoticeAction.Read, notice)
            }
            if (cached != null && opening == link && state.value.screen == Screen.Notices) {
                opening = null
                go(Screen.Detail(cached))
            }
        }
    }

    private fun reopen() {
        val link = opening ?: return
        if (state.value.agenda?.items?.any { it.page == link } != true) return
        if (state.value.screen == Screen.Notices) {
            opening = null
            open(link)
        }
    }

    private suspend fun readGoogle() {
        runCatching { io { googleData() } }.onSuccess { data -> state.update { it.copy(google = data) } }
    }

    fun google(cmd: String, token: String? = null) {
        if (blocked()) return
        if (state.value.googleBusy) return
        state.update { it.copy(googleBusy = true, googleError = "") }
        viewModelScope.launch {
            try {
                io { syncGoogle(app, cmd, token) }
            } catch (e: Exception) {
                val message = if (e is uniffi.lumus_core.LumusException) e.message else null
                val error = message ?: "Chưa đồng bộ được. Kiểm tra kết nối và quyền Google Calendar."
                state.update { it.copy(googleError = error, message = error) }
            } finally {
                readGoogle()
                loadPersonal()
                state.update { it.copy(googleBusy = false) }
            }
        }
    }

    fun resume() {
        if (sampling) return
        if (state.value.studies?.ready != true) return
        viewModelScope.launch { loadNotices(); readGoogle(); loadPersonal() }
        syncChanges()
    }

    fun syncChanges(change: ChangeInfo? = null, action: ChangeAction? = null): Job = viewModelScope.launch {
        if (sampling) return@launch
        changesLock.lock()
        try {
            if (change != null) state.update { it.copy(applying = true) }
            val list = io { if (change != null && action != null) changeAction(change.id, action) else scanChanges() }
            if (list != state.value.changes || change != null) {
                state.update { it.copy(changes = list) }
                loadPersonal()
                loadLessons()
                state.value.selectedDay?.let { showCalendar(it, force = true) }
                val cached = io { cachedExams() }
                state.update { it.copy(exams = cached ?: it.exams?.copy(rows = emptyList(), hidden = emptyList())) }
            }
        } catch (e: LumusException) {
            say(e.message ?: "Không cập nhật được lịch.")
            if (change != null) syncChanges()
        } finally {
            state.update { it.copy(applying = false) }
            changesLock.unlock()
        }
    }

    // Exams

    fun loadExams(refresh: Boolean) {
        if (sampling) return
        if (examJob?.isActive == true) return
        examJob = viewModelScope.launch { refreshExams(refresh) }
    }

    private suspend fun refreshExams(refresh: Boolean) {
        state.update { it.copy(examsLoading = true) }
        try {
            if (!refresh && state.value.exams == null) {
                val cached = io { cachedExams() }
                if (cached != null) state.update { it.copy(exams = cached) }
            }
            val book = io { exams(refresh) }
            state.update { it.copy(exams = book, examsLoading = false) }
        } catch (e: LumusException) {
            state.update { it.copy(examsLoading = false) }
            fail(e)
        }
    }

    private fun examChange(change: () -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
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
    suspend fun setExamTime(key: String, input: String): Boolean = if (blocked()) false else try {
        val ok = io { examTime(key, input) }
        if (ok) state.update { it.copy(exams = io { exams(false) }) }
        ok
    } catch (e: LumusException) {
        fail(e)
        false
    }

    // News

    fun loadNews(refresh: Boolean) {
        if (sampling) return
        if (state.value.newsLoading || newsJob?.isActive == true) return
        newsJob = viewModelScope.launch {
            state.update { it.copy(newsLoading = true) }
            if (state.value.news == null) {
                val cached = io { cachedNews(state.value.newsQuery) }
                if (cached.posts.isNotEmpty()) state.update { it.copy(news = cached) }
            }
            var book = fetchNews { news(refresh, it) }
            state.update { it.copy(news = book) }
            // The first pages arrive one by one, as on the desktop.
            while (book.pages in 1u until book.initial && !book.end && book.error == null) {
                book = fetchNews { newsMore(it) }
                state.update { it.copy(news = book) }
            }
            state.update { it.copy(newsLoading = false) }
            syncChanges()
        }
    }

    fun moreNews() = viewModelScope.launch {
        if (blocked()) return@launch
        if (state.value.newsLoading) return@launch
        state.update { it.copy(newsLoading = true) }
        val book = fetchNews { newsMore(it) }
        state.update { it.copy(news = book, newsLoading = false) }
        syncChanges()
    }

    private suspend fun fetchNews(fetch: (String) -> NewsBook): NewsBook {
        val query = state.value.newsQuery
        val book = io { fetch(query) }
        return if (query == state.value.newsQuery) book else io { cachedNews(state.value.newsQuery) }
    }

    fun searchNews(query: String) {
        if (sampling) return
        state.update { it.copy(newsQuery = query) }
        // Filtering reads the kept posts only; the feed is downloaded once per refresh.
        searchJob?.cancel()
        searchJob = viewModelScope.launch {
            if (query.isNotBlank()) delay(200)
            val book = io { cachedNews(query) }
            if (state.value.newsQuery == query) state.update { it.copy(news = book) }
        }
    }

    fun filterNews(filter: NewsFilter) = state.update { it.copy(newsFilter = filter) }
    fun topicNews(topic: String?) = state.update { it.copy(newsTopic = topic) }

    private fun newsChange(change: () -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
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
        if (blocked()) return@launch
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

    // Sample data and the tour

    val sampling get() = state.value.sample

    /** True, with a note, while the sample data is shown: nothing is saved, sent or fetched then. */
    private fun blocked(): Boolean {
        if (sampling) say("Đang xem dữ liệu mẫu, thao tác này không có tác dụng.")
        return sampling
    }

    private var real: UiState? = null
    private var realBack: List<Screen> = emptyList()
    private var samples: uniffi.lumus_core.SampleData? = null
    private var tourSample = false
    private val missing = mutableSetOf<Int>()

    /** Swaps the real screens for the sample set; [then] runs once it is showing. */
    fun startSample(then: () -> Unit = {}) {
        if (sampling) return then()
        listOf(refreshJob, examJob, newsJob, searchJob, catalogJob, subjectJob, calendarJob).forEach { it?.cancel() }
        viewModelScope.launch {
            val d = io { sampleData() }
            val ahead = io { sampleLessons(java.time.LocalDate.now().toString(), 2u) }
            val before = state.value
            real = before.copy(loading = false, examsLoading = false, newsLoading = false, subjectsLoading = false, subjectLoading = false, tour = null)
            realBack = back.toList()
            back.clear()
            samples = d
            state.value = UiState(
                sample = true, faculties = before.faculties, sites = d.sites,
                studies = uniffi.lumus_core.StudiesInfo(before.faculties.firstOrNull()?.key, null, null, true),
                agenda = d.deadlines, inbox = Inbox(d.notices), exams = d.exams, news = d.news, subjects = d.subjects,
                portal = d.portal, lessonsAhead = ahead,
            )
            then()
        }
    }

    /** Back to the real state, as it was. */
    fun exitSample() {
        val before = real ?: return
        listOf(newsJob, searchJob, calendarJob).forEach { it?.cancel() }
        real = null
        samples = null
        tourSample = false
        missing.clear()
        back.clear()
        back.addAll(realBack)
        state.value = before.copy(canGoBack = back.isNotEmpty())
    }

    private fun showStep(step: Int) {
        val settings = TOUR[step].settings
        if (settings != (state.value.screen == Screen.Settings)) {
            back.clear()
            state.update { it.copy(screen = Screen.Home, canGoBack = false) }
            if (settings) go(Screen.Settings)
        }
        state.update { it.copy(tour = step, query = null) }
    }

    /** Starts the tour. Before the first setup there is nothing to show, so it runs on the sample data. */
    fun startTour() {
        app.introSeen = true
        missing.clear()
        if (state.value.studies?.ready != true && !sampling) {
            tourSample = true
            startSample { showStep(0) }
        } else {
            showStep(0)
        }
    }

    fun tourNext() {
        tourMove(state.value.tour ?: return, 1)
    }

    fun tourPrev() {
        tourMove(state.value.tour ?: return, -1)
    }

    /** The highlighted element is not on this screen: skip its step. */
    fun tourMissing(step: Int) {
        if (state.value.tour != step) return
        missing.add(step)
        tourMove(step, 1)
    }

    private fun tourMove(from: Int, dir: Int) {
        val next = nextTourStep(from, dir, TOUR.size, missing)
        if (next == null) endTour() else showStep(next)
    }

    fun endTour() {
        if (state.value.tour == null) return
        TourBounds.current = null
        state.update { it.copy(tour = null) }
        back.clear()
        state.update { it.copy(screen = Screen.Home, canGoBack = false) }
        if (tourSample) {
            exitSample()
            if (state.value.studies?.ready != true) state.update { it.copy(screen = Screen.Setup, canGoBack = false) }
        }
    }

    // Timetable

    private suspend fun loadLessons() {
        val from = java.time.LocalDate.now()
        if (sampling) return
        val (info, ahead) = io { portalInfo() to lessons(from.toString(), 2u) }
        state.update { it.copy(portal = info, lessonsAhead = ahead) }
    }

    fun openWeek() {
        val today = java.time.LocalDate.now()
        go(Screen.Week)
        showCalendar(today)
    }

    private var calendarJob: Job? = null
    fun showCalendar(day: java.time.LocalDate, month: Boolean = state.value.month, force: Boolean = false) {
        val range = visibleDays(day, month)
        val previous = state.value
        val same = previous.selectedDay?.let { visibleDays(it, previous.month) } == range
        state.update { it.copy(selectedDay = day, month = month, week = if (same) it.week else emptyList()) }
        if (same && !force && (previous.week.isNotEmpty() || calendarJob?.isActive == true)) return
        calendarJob?.cancel()
        calendarJob = viewModelScope.launch {
            val days = io { if (sampling) sampleLessons(range.first().toString(), range.size.toUInt()) else lessons(range.first().toString(), range.size.toUInt()) }
            state.update { it.copy(week = days) }
        }
    }

    fun startPortal() {
        if (blocked()) return
        if (state.value.portalPhase == PortalPhase.Idle) state.update { it.copy(portalPhase = PortalPhase.Login) }
    }

    fun closePortal() {
        if (state.value.portalPhase == PortalPhase.Login) state.update { it.copy(portalPhase = PortalPhase.Idle) }
    }

    fun portalMessage(body: String) {
        val phase = state.value.portalPhase
        val next = phase.afterMessage(body)
        if (phase == next) return
        state.update { it.copy(portalPhase = next) }
        if (next == PortalPhase.Reading) viewModelScope.launch { io { portalPrepare() } }
        if (next == PortalPhase.Saving) savePortal(body)
    }

    private fun savePortal(answer: String) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val info = io { portalSave(answer) }
            loadLessons()
            syncChanges()
            state.value.selectedDay?.let { showCalendar(it, force = true) }
            examJob?.cancel()
            loadExams(false)
            say(if (info.classes == 0u) "Portal chưa có lớp nào trong học kỳ này." else "Đã cập nhật thời khoá biểu.")
        } catch (e: LumusException) {
            say(e.message ?: "Không cập nhật được thời khoá biểu. Hãy thử lại.")
        } finally {
            state.update { it.copy(portalPhase = PortalPhase.Idle) }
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
        // Tasks, deadlines or alert hours may have moved: aim the exact alarm at the new nearest mark.
        io { ReminderAlarm.schedule(getApplication()) }
    }

    fun newTask() {
        val due = java.time.LocalDate.now().format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy"))
        go(Screen.Task(blankTask("23:59 $due")))
    }

    fun editTask(id: ULong) {
        state.value.personal.firstOrNull { it.id == id }?.let { go(Screen.Task(it)) }
    }

    suspend fun saveTask(task: PersonalTask): Boolean = if (blocked()) false else try {
        io { personalSave(task) }
        loadPersonal()
        syncChanges()
        goBack()
        true
    } catch (e: LumusException) {
        fail(e)
        false
    }

    fun deleteTask(id: ULong) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            io { personalDelete(id) }
            loadPersonal()
            syncChanges()
            goBack()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun setDone(id: ULong, done: Boolean) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            io { personalDone(id, done) }
            loadPersonal()
            syncChanges()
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
        if (blocked()) return@launch
        state.update { it.copy(alerts = s) }
        try {
            io { saveAlertSettings(s) }
            io { ReminderAlarm.schedule(getApplication()) }
            syncChanges()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun preset(mode: AlertMode) = viewModelScope.launch {
        if (blocked()) return@launch
        val current = state.value.alerts ?: return@launch
        try {
            saveAlerts(io { alertPreset(current, mode) })
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Courses

    fun loadSubjects(online: Boolean) {
        if (sampling) return
        if (catalogJob?.isActive == true) return
        catalogJob = viewModelScope.launch { refreshSubjects(online) }
    }

    private suspend fun refreshSubjects(online: Boolean) {
        state.update { it.copy(subjectsLoading = true) }
        try {
            if (online && state.value.subjects == null) {
                val cached = io { subjects(false) }
                if (cached.subjects.isNotEmpty()) state.update { it.copy(subjects = cached) }
            }
            val list = io { subjects(online) }
            state.update { it.copy(subjects = list, subjectsLoading = false) }
        } catch (e: LumusException) {
            state.update { it.copy(subjectsLoading = false) }
            fail(e)
        }
    }

    val progress = app.progress

    fun setEnded(info: SubjectInfo) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            io { subjectSetEnded(info.id, !info.ended) }
            loadLessons()
            state.value.selectedDay?.let { showCalendar(it, force = true) }
            refreshSubjects(false)
        } catch (e: LumusException) { fail(e) }
    }

    fun schoolDocument(curriculum: Boolean, open: (String) -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
        if (state.value.pdfLoading) return@launch
        state.update { it.copy(pdfLoading = true) }
        try {
            val path = io { schoolPdf(curriculum) }
            if (state.value.screen == Screen.Home && state.value.tab == (if (curriculum) Tab.SUBJECTS else Tab.EXAMS)) open(path)
        } catch (e: LumusException) { fail(e) }
        finally { state.update { it.copy(pdfLoading = false) } }
    }

    fun chooseTerm(term: String?) = state.update { it.copy(subjectTerm = term) }

    fun openSubject(info: SubjectInfo) {
        if (sampling) {
            go(Screen.Subject(info))
            state.update { it.copy(subject = samples?.details?.firstOrNull { d -> d.id == info.id }, subjectLoading = false) }
            return
        }
        state.update { it.copy(subject = null, subjectLoading = true) }
        go(Screen.Subject(info))
        subjectJob?.cancel()
        subjectJob = viewModelScope.launch {
            try {
                val detail = io { subjectDetail(info.id) }
                state.update { it.copy(subject = detail, subjectLoading = false) }
                val contacts = io { subjectContacts(info.id) }
                state.update { ui ->
                    ui.copy(subject = ui.subject?.copy(teachers = contacts.teachers, errors = contacts.errors))
                }
            } catch (e: LumusException) {
                state.update { it.copy(subjectLoading = false) }
                fail(e)
            }
        }
    }

    /** Downloads a document unless it is already on the phone, then hands back its path. */
    fun download(index: UInt, open: (String) -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
        if (state.value.downloading != null) return@launch
        val id = state.value.subject?.id ?: return@launch
        state.update { it.copy(downloading = id to index) }
        try {
            val detail = io { subjectDownload(id, index) }
            if ((state.value.screen as? Screen.Subject)?.info?.id != id) return@launch
            state.update { it.copy(subject = detail) }
            detail.docs.firstOrNull { it.index == index }?.path?.let(open)
        } catch (e: LumusException) {
            fail(e)
        } finally {
            progress.value = null
            state.update { it.copy(downloading = null) }
        }
    }

    fun removeDoc(index: UInt) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val detail = io { subjectRemove(index) }
            state.update { it.copy(subject = detail) }
        } catch (e: LumusException) {
            fail(e)
        }
    }
}
