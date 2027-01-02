package io.lumus.android

import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.ChangeAction
import uniffi.lumus_core.scanChanges
import uniffi.lumus_core.changeAction
import uniffi.lumus_core.subjectClose
import uniffi.lumus_core.subjectSetEnded
import uniffi.lumus_core.schoolPdf
import uniffi.lumus_core.schoolTimetablePdf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import android.net.Uri
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.viewModelScope
import androidx.work.WorkManager
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.lumus_core.FitNhomChoice
import uniffi.lumus_core.SubmitConsent
import uniffi.lumus_core.SubmitOutcome
import uniffi.lumus_core.accountEpoch
import uniffi.lumus_core.cancelLogin
import uniffi.lumus_core.registerLogin
import uniffi.lumus_core.removeDownloadedSubject
import uniffi.lumus_core.signOutAll as coreSignOutAll
import uniffi.lumus_core.signOutAndWipe as coreSignOutAndWipe
import uniffi.lumus_core.submitInspect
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
import uniffi.lumus_core.subjectMerge
import uniffi.lumus_core.subjectNewItems
import uniffi.lumus_core.subjectRemove
import uniffi.lumus_core.subjectSplit
import uniffi.lumus_core.subjects
import uniffi.lumus_core.alertPreset
import uniffi.lumus_core.alertSettings
import uniffi.lumus_core.beginLogin
import uniffi.lumus_core.cachedDeadlines
import uniffi.lumus_core.classroomData
import uniffi.lumus_core.classroomDisconnect
import uniffi.lumus_core.classroomMode as coreClassroomMode
import uniffi.lumus_core.classroomSync
import uniffi.lumus_core.deadlines
import uniffi.lumus_core.examChoose
import uniffi.lumus_core.examReset
import uniffi.lumus_core.examRestore
import uniffi.lumus_core.examTime
import uniffi.lumus_core.exams
import uniffi.lumus_core.faculties
import uniffi.lumus_core.lessons
import uniffi.lumus_core.logout
import uniffi.lumus_core.news
import uniffi.lumus_core.NewsPreview
import uniffi.lumus_core.newsStream
import uniffi.lumus_core.timetableSubjects
import uniffi.lumus_core.sampleTimetableSubjects
import uniffi.lumus_core.newsBookmark
import uniffi.lumus_core.newsIgnore
import uniffi.lumus_core.newsMore
import uniffi.lumus_core.newsReminder
import uniffi.lumus_core.newsScan
import uniffi.lumus_core.newsScanProgress
import uniffi.lumus_core.notices
import uniffi.lumus_core.personalDelete
import uniffi.lumus_core.personalDone
import uniffi.lumus_core.completedKeys
import uniffi.lumus_core.CommandAnswer
import uniffi.lumus_core.CommandPlace
import uniffi.lumus_core.EditForm
import uniffi.lumus_core.commandAgree
import uniffi.lumus_core.commandDismiss
import uniffi.lumus_core.commandForget
import uniffi.lumus_core.commandIdle
import uniffi.lumus_core.commandNext
import uniffi.lumus_core.commandPick
import uniffi.lumus_core.commandSave
import uniffi.lumus_core.commandSay
import uniffi.lumus_core.editForm
import uniffi.lumus_core.editSave
import uniffi.lumus_core.editUndo
import kotlinx.coroutines.async
import uniffi.lumus_core.setCompleted
import uniffi.lumus_core.personalSave
import uniffi.lumus_core.personalTasks
import uniffi.lumus_core.portalInfo
import uniffi.lumus_core.portalPrepare
import uniffi.lumus_core.portalSave
import uniffi.lumus_core.sampleData
import uniffi.lumus_core.sampleLessons
import uniffi.lumus_core.saveAlertSettings
import uniffi.lumus_core.saveStudies
import uniffi.lumus_core.setSiteEnabled as coreSetSiteEnabled
import uniffi.lumus_core.sites
import uniffi.lumus_core.statuses
import uniffi.lumus_core.studies

sealed interface Screen {
    /** [about] is what Hỏi Lumus was opened from, for "buổi này" and "bài này". */
    class Assistant(val ask: Boolean = false, initial: String = "", image: Uri? = null, val about: About? = null) : Screen {
        val input = androidx.compose.runtime.mutableStateOf(initial)
        internal val chat = LumusChat()
        val posted = androidx.compose.runtime.mutableStateOf("")
        val course = androidx.compose.runtime.mutableStateOf("")
        val imagePending = androidx.compose.runtime.mutableStateOf(image)
        val analyze = androidx.compose.runtime.mutableStateOf(!ask && initial.isNotBlank())
        // Start listening once this screen is showing, for the "Nói với Lumus" shortcut.
        val listen = androidx.compose.runtime.mutableStateOf(false)
        internal var captureListening = false
    }
    class ScanReview(val rows: List<uniffi.lumus_core.InsightRow>, val course: String, val posted: String) : Screen
    data object Setup : Screen
    data object Welcome : Screen
    data object Connect : Screen
    data object Home : Screen
    data object Notices : Screen
    data class Article(val post: uniffi.lumus_core.NewsPost) : Screen
    data class Reader(val notice: NoticeInfo) : Screen
    data object Settings : Screen
    data object Alerts : Screen
    data object Accounts : Screen
    data object Week : Screen
    data object Exams : Screen
    data class Detail(val item: Deadline) : Screen
    data class Login(val site: SiteInfo, val request: LoginRequest) : Screen
    data class Task(val task: PersonalTask, val reminder: NewsReminder? = null, val suggestion: Correction? = null) : Screen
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
    CALENDAR("Lịch"),
    SUBJECTS("Môn học"),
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

/** [done] runs when the offer to go back lapses. */
class Undo(val text: String, val back: () -> Unit, val task: String? = null, val done: () -> Unit = {})

/** Offers a way back; an earlier offer is settled first. */
internal fun MutableStateFlow<UiState>.offerUndo(undo: Undo) {
    value.undo?.done?.invoke()
    update { it.copy(undo = undo) }
}

/** Ends the offer once: a lapse after Hoàn tác, or a second lapse, does nothing. */
internal fun MutableStateFlow<UiState>.settleUndo(undo: Undo, back: Boolean) {
    if (value.undo !== undo) return
    update { it.copy(undo = null) }
    if (back) undo.back() else undo.done()
}

/** Hides [n] at once; [commit] deletes it when the offer lapses and calls back when it has. */
internal fun MutableStateFlow<UiState>.offerDelete(n: NoticeInfo, commit: (done: () -> Unit) -> Unit) {
    val show = { update { it.copy(deleting = it.deleting - n) } }
    offerUndo(Undo("Đã xoá thông báo", back = show) { commit(show) })
    update { it.copy(deleting = it.deleting + n) }
}

/** [toggle] hides the post now and, on Hoàn tác, brings it back. */
internal fun MutableStateFlow<UiState>.offerHide(toggle: () -> Unit) {
    toggle()
    offerUndo(Undo("Đã ẩn tin", back = toggle))
}

data class UiState(
    val screen: Screen = Screen.Home,
    val tab: Tab = Tab.TODAY,
    val query: String? = null,
    val studies: StudiesInfo? = null,
    val faculties: List<FacultyInfo> = emptyList(),
    val sites: List<SiteInfo> = emptyList(),
    val connectingSites: Set<String> = emptySet(),
    val agenda: Deadlines? = null,
    val classroom: ClassroomData = ClassroomData(),
    val classroomBusy: Boolean = false,
    val classroomError: String = "",
    val google: GoogleData = GoogleData(),
    val googleBusy: Boolean = false,
    val googleError: String = "",
    val completed: Set<String> = emptySet(),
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
    // Browsing another term must leave Today's colors unchanged.
    val termSubjects: List<String> = emptyList(),
    val todaySubjects: List<String> = emptyList(),
    val twoCampuses: Boolean = false,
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
    val newsLoadingMore: Boolean = false,
    val message: String? = null,
    // Something just removed that can still be brought back.
    val undo: Undo? = null,
    // Notices hidden from the inbox but not yet deleted, while Hoàn tác is offered.
    val deleting: Set<NoticeInfo> = emptySet(),
    // "Thử dữ liệu mẫu": the screens show the core's sample set and nothing is saved, sent or fetched.
    val sample: Boolean = false,
    // Debug builds only: the sample strip stays off the screen captures.
    val captureAt: Long? = null,
    val captureLive: Boolean = false,
    val correction: Correction? = null,
    // Keep the original quote and report identity out of synced personal notes.
    val taskSuggestions: Map<ULong, Correction> = emptyMap(),
    val navDepth: Int = 0,
    val bootReady: Boolean = false,
    val incoming: Screen.Assistant? = null,
    val submit: SubmitSession? = null,
    val editing: Editing? = null,
    // What a launcher shortcut asked for, held until setup is known.
    val shortcut: String? = null,
) {
    val canGoBack: Boolean get() = navDepth > 0
}

/** The week strip of Hôm nay. */
// A day past the week, so a moved class can be compared with its usual room.
private const val LESSON_DAYS = 8u

fun blankTask(due: String = ""): PersonalTask = PersonalTask(0uL, "", "", due, "", false, "", "")

class LumusModel(application: android.app.Application) : androidx.lifecycle.AndroidViewModel(application) {
    private val app = application as LumusApp
    internal val reports = mutableMapOf<String, ReportDraft>()
    private val state = MutableStateFlow(UiState())
    internal fun offerCorrection(item: Correction?) = state.update { it.copy(correction = item) }
    val ui: StateFlow<UiState> = state
    // A notification can arrive before the first list is loaded.
    private var opening: String? = null
    private var sessionGen = 0L
    private var submitSlot = 0
    private val back = ArrayDeque<Screen>()
    private var newsJob: Job? = null
    private var newsMoreJob: Job? = null
    private var searchJob: Job? = null
    private var catalogJob: Job? = null
    private var subjectJob: Job? = null
    private var refreshJob: Job? = null
    private var examJob: Job? = null
    private var classroomJob: Job? = null
    private var classroomRevision = 0L
    private var googleJob: Job? = null
    private var downloadJob: Job? = null
    private var changesJob: Job? = null
    private var remindJob: Job? = null
    private var loginJob: Job? = null
    private var submitJob: Job? = null
    private var startingSample = false

    private val inboxStore = app.inboxStore
    private val alertLock = kotlinx.coroutines.sync.Mutex()
    private val inboxLock = kotlinx.coroutines.sync.Mutex()
    private val changesLock = kotlinx.coroutines.sync.Mutex()
    private val loginOpsLock = kotlinx.coroutines.sync.Mutex()

    init {
        viewModelScope.launch {
            app.loginSync.connecting.collect { active ->
                state.update { it.copy(connectingSites = active) }
            }
        }
        viewModelScope.launch {
            app.loginSync.events.collect { event ->
                if (sampling || state.value.studies?.ready != true) return@collect
                val gen = sessionGen
                when (event) {
                    is LoginSyncEvent.Authenticated -> {
                        val loginGen = ++sessionGen
                        back.removeAll { it is Screen.Reader }
                        if (state.value.screen is Screen.Reader) goBack()
                        state.update { it.copy(inbox = Inbox(), navDepth = back.size) }
                        val list = runCatching { io { sites() } }.getOrNull() ?: return@collect
                        if (loginGen == sessionGen) {
                            state.update { it.copy(sites = list) }
                            loadNotices()
                        }
                    }
                    is LoginSyncEvent.Completed -> {
                        val list = runCatching { io { sites() } }.getOrNull() ?: state.value.sites
                        if (gen != sessionGen) return@collect
                        val loaded = event.deadlines
                        if (loaded != null) {
                            val currentEpoch = runCatching { io { accountEpoch() } }.getOrNull()
                            if (currentEpoch == null || loaded.epoch != currentEpoch) {
                                state.update { it.copy(sites = list, message = "Đã đăng nhập Courses ${event.siteName}.") }
                                if (app.loginSync.connecting.value.isEmpty()) reloadProfile()
                                return@collect
                            }
                            val failed = loaded.failures.joinToString("\n") { f ->
                                "${list.firstOrNull { it.key == f.site }?.name ?: f.site}: ${f.message}"
                            }
                            val display = mergeDeadlines(
                                state.value.agenda,
                                loaded,
                                event.startedStatusSeq,
                                app.loginSync.submittedSnapshot(),
                            )
                            state.update {
                                it.copy(
                                    sites = list,
                                    agenda = display.withClassroom(it.agenda),
                                    loading = false,
                                    subjects = null,
                                    subject = null,
                                    subjectTerm = null,
                                    exams = null,
                                    news = null,
                                    message = failed.ifEmpty { "Đã đăng nhập Courses ${event.siteName}." },
                                )
                            }
                            reopen()
                            viewModelScope.launch { checkStatuses(loaded, gen) }
                            loadExams(true)
                            if (state.value.tab == Tab.SUBJECTS) loadSubjects(true)
                            if (state.value.tab == Tab.NEWS) loadNews(true)
                        } else {
                            state.update { it.copy(sites = list, message = "Đã đăng nhập Courses ${event.siteName}.") }
                            if (app.loginSync.connecting.value.isEmpty()) reloadProfile()
                        }
                    }
                    is LoginSyncEvent.Failed -> {
                        val list = runCatching { io { sites() } }.getOrNull() ?: state.value.sites
                        if (gen == sessionGen) state.update { it.copy(sites = list, message = event.message) }
                    }
                }
            }
        }
        viewModelScope.launch {
            val (s, f, cached) = io { Triple(studies(), faculties(), cachedDeadlines()) }
            val completed = try {
                io { completedKeys().toSet() }
            } catch (e: LumusException) {
                fail(e)
                emptySet()
            }
            // Keep a screen a notification already opened; only an unfinished setup takes over.
            state.update { it.copy(studies = s, faculties = f, agenda = cached, completed = completed, screen = if (s.ready) it.screen else Screen.Welcome, bootReady = true) }
            loadNotices()
            readGoogle()
            if (s.ready) {
                readClassroom()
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

    /** Hides something and keeps a way back; an earlier offer is settled first. */
    fun offerUndo(undo: Undo) = state.offerUndo(undo)

    fun settleUndo(undo: Undo, back: Boolean) = state.settleUndo(undo, back)

    /** The notice leaves the list at once and is deleted only when Hoàn tác is no longer offered. */
    fun deleteNotice(n: NoticeInfo) {
        if (blocked()) return
        val report = state.value.inbox.groups[n]?.takeIf { it.quote.isNotBlank() }?.correction()
        state.offerDelete(n) { done -> noticeAction(NoticeAction.Delete, n).invokeOnCompletion { done() } }
        if (state.value.screen == Screen.Reader(n)) goBack()
        if (report != null) offerCorrection(report)
    }

    fun hideNews(link: String) {
        if (blocked()) return
        state.offerHide { ignore(link) }
    }

    fun notify(text: String) = say(text)

    fun go(screen: Screen) {
        // A quick second tap must not open the same page twice.
        if (screen == state.value.screen) return
        back.addLast(state.value.screen)
        state.update { it.copy(screen = screen, navDepth = back.size, correction = null) }
        when (screen) {
            Screen.Notices -> if (!sampling) viewModelScope.launch { loadNotices() }
            Screen.Alerts -> loadAlerts()
            else -> Unit
        }
    }

    /** The full exams list, reached from Lịch or from an exam on Hôm nay. */
    fun openExams() {
        state.update { it.copy(query = null) }
        go(Screen.Exams)
        if (!sampling && state.value.exams == null && !state.value.examsLoading) loadExams(false)
    }

    /** The exams list with Lịch behind it, for links that used to open the Lịch thi tab. */
    fun showExams() {
        showTab(Tab.CALENDAR)
        openExams()
    }

    /** Returns false when there is nothing to go back to, so the activity can close. */
    fun goBack(): Boolean {
        val previous = back.removeLastOrNull() ?: return false
        val current = state.value.screen
        if (current is Screen.Subject) subjectJob?.cancel()
        if (current is Screen.Login) loginJob?.cancel()
        if (current == Screen.Notices || (current is Screen.Reader && previous != Screen.Notices)) opening = null
        state.update { it.copy(screen = previous, navDepth = back.size, correction = null, query = if (current == Screen.Exams) null else it.query) }
        return true
    }

    private fun replaceScreen(screen: Screen) {
        if (state.value.screen is Screen.Reader && back.lastOrNull() == Screen.Notices) {
            back.removeLastOrNull()
        }
        state.update { it.copy(screen = screen, navDepth = back.size, correction = null) }
    }

    /** Opens a tab from a guide article, dropping the screens in between. */
    fun showTab(tab: Tab) {
        back.clear()
        state.update { it.copy(screen = Screen.Home, navDepth = 0) }
        selectTab(tab)
    }

    private var tabChosen = false
    fun search(query: String?) {
        state.update { it.copy(query = query) }
        if (state.value.screen == Screen.Home && state.value.tab == Tab.NEWS) searchNews(query.orEmpty())
    }

    fun selectTab(tab: Tab) {
        tabChosen = true
        // A news search never stays on behind a closed field.
        if (state.value.newsQuery.isNotEmpty()) searchNews("")
        state.update { it.copy(tab = tab, query = null, correction = null) }
        if (tab == Tab.CALENDAR) showCalendar(state.value.selectedDay ?: java.time.LocalDate.now())
        if (sampling) return
        app.lastTab = tab
        val s = state.value
        if (tab == Tab.CALENDAR && s.exams == null && !s.examsLoading) loadExams(false)
        if (tab == Tab.NEWS && s.news == null && !s.newsLoading) loadNews(false)
        if (tab == Tab.SUBJECTS && s.subjects == null && !s.subjectsLoading) loadSubjects(true)
    }

    private suspend fun loadNotices(action: NoticeAction? = null, selection: List<NoticeInfo> = emptyList()): Boolean {
        val gen = sessionGen
        inboxLock.lock()
        try {
            if (gen != sessionGen) return false
            val epoch = accountEpoch()
            val loaded = io { inboxStore.update(action, selection) }
            if (epoch != accountEpoch()) return false
            val inbox = inboxForSession(gen, sessionGen, loaded) ?: return false
            fun stale(screen: Screen) = screen is Screen.Reader && screen.notice !in inbox.items
            back.removeAll(::stale)
            if (stale(state.value.screen)) goBack()
            state.update { it.copy(inbox = inbox, navDepth = back.size) }
            refreshNewItems()
            return true
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            if (gen == sessionGen) say("Không cập nhật được hộp thông báo.")
            return false
        } finally { inboxLock.unlock() }
    }

    fun decideNotice(group: uniffi.lumus_core.NoticeGroup, choice: uniffi.lumus_core.NoticeChoice, due: String) = viewModelScope.launch {
        if (blocked() || sampling) return@launch
        val gen = sessionGen
        try {
            io { uniffi.lumus_core.noticeDecision(group.group, group.version, choice.action, choice.member, due) }
            if (gen != sessionGen) return@launch
            if (state.value.screen == Screen.Reader(group.head)) goBack()
            if (choice.action in listOf("split", "dismiss", "undo")) offerCorrection(group.correction(choice.action == "split"))
            loadNotices()
            if (gen == sessionGen) loadPersonal()
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }

    fun noticeAction(action: NoticeAction, n: NoticeInfo? = null) = viewModelScope.launch {
        if (blocked()) return@launch
        val selection = if (n == null) state.value.inbox.items else listOf(n)
        if (loadNotices(action, selection) && action == NoticeAction.Delete && n != null && state.value.screen == Screen.Reader(n)) goBack()
    }

    fun readNotice(n: NoticeInfo, keepOpening: Boolean = false) {
        if (!keepOpening) opening = null
        go(Screen.Reader(n))
        if (sampling) {
            state.update { it.copy(inbox = it.inbox.copy(read = it.inbox.read + n)) }
        } else {
            noticeAction(NoticeAction.Read, n)
        }
    }

    fun saveChoice(faculty: String, major: String?, program: String?, firstRun: Boolean = false) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val (s, sites) = io {
                saveStudies(faculty, major, program)
                studies() to sites()
            }
            back.clear()
            val next = if (!s.ready) Screen.Setup else if (firstRun) Screen.Connect.also { back.addLast(Screen.Welcome) } else Screen.Home
            state.update { it.copy(studies = s, sites = sites, screen = next, navDepth = back.size, exams = null, news = null) }
            if (s.ready) {
                readClassroom()
                reloadProfile()
                syncChanges()
            } else {
                say("Chọn chương trình đào tạo để biết trang Courses của bạn.")
            }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    private fun reloadProfile(keepMessage: String? = null) {
        refreshJob?.cancel()
        examJob?.cancel()
        newsJob?.cancel()
        newsMoreJob?.cancel()
        catalogJob?.cancel()
        subjectJob?.cancel()
        state.update {
            val kept = it.agenda?.takeIf { _ -> it.classroom.email.isNotBlank() }?.onlyClassroom()
            it.copy(agenda = kept, subjects = null, subject = null, subjectTerm = null,
                portal = null, lessonsAhead = emptyList(), week = emptyList(),
                subjectsLoading = false, exams = null, news = null, newsLoading = false, newsLoadingMore = false)
        }
        refresh(keepMessage)
        loadExams(true)
        if (state.value.tab == Tab.SUBJECTS) loadSubjects(true)
        if (state.value.tab == Tab.NEWS) loadNews(true)
    }

    fun refresh(keepMessage: String? = null) {
        if (sampling) return
        refreshClassroom()
        if (refreshJob?.isActive == true) return
        val gen = sessionGen
        refreshJob = viewModelScope.launch { refreshAgenda(gen, keepMessage) }
    }

    private suspend fun refreshAgenda(gen: Long, keepMessage: String? = null) {
        state.update { it.copy(loading = true) }
        try {
            val list = io { sites() }
            if (gen != sessionGen) return
            state.update { it.copy(sites = list) }
            loadPersonal()
            loadLessons()
            if (gen != sessionGen) return
            if (list.none { it.enabled && it.signedIn }) {
                state.update { s -> s.copy(loading = false,
                    agenda = s.agenda?.takeIf { s.classroom.email.isNotBlank() }?.onlyClassroom()) }
                reopen()
                return
            }
            val startedStatus = app.loginSync.currentStatusSeq()
            val loaded = io { deadlines() }
            if (gen != sessionGen) return
            val currentEpoch = io { accountEpoch() }
            if (gen != sessionGen || loaded.epoch != currentEpoch) return
            val failed = loaded.failures.joinToString("\n") { f ->
                "${list.firstOrNull { it.key == f.site }?.name ?: f.site}: ${f.message}"
            }
            val display = mergeDeadlines(
                state.value.agenda,
                loaded,
                startedStatus,
                app.loginSync.submittedSnapshot(),
            )
            state.update { it.copy(agenda = display.withClassroom(it.agenda), loading = false, message = failed.ifEmpty { keepMessage }) }
            reopen()
            io { ReminderAlarm.schedule(getApplication()) }
            checkStatuses(loaded, gen)
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }

    // Submission states cost one request per item, so ask for the nearest ones only.
    private suspend fun checkStatuses(agenda: Deadlines, gen: Long) = coroutineScope {
        val now = System.currentTimeMillis() / 1000
        for ((site, items) in unchecked(agenda.items, now)) {
            launch {
                val started = app.loginSync.currentStatusSeq()
                val updates = try {
                    io { statuses(site, items.map { StatusRequest(it.id, it.team) }) }
                } catch (e: LumusException) {
                    return@launch
                }
                if (gen != sessionGen) return@launch
                val byId = updates.associate { it.id to it.status }
                state.update { s ->
                    val current = s.agenda ?: return@update s
                    s.copy(
                        agenda = current.copy(
                            items = current.items.map { d ->
                                if (d.site == site && (app.loginSync.submittedStatus(site, d.id)?.seq ?: 0L) <= started) {
                                    byId[d.id]?.let { d.copy(status = it) } ?: d
                                } else {
                                    d
                                }
                            },
                        ),
                    )
                }
            }
        }
    }

    fun startLogin(site: SiteInfo) {
        if (blocked()) return
        val gen = sessionGen
        loginJob?.cancel()
        loginJob = viewModelScope.launch {
            try {
                val request = io { beginLogin(site.key) }
                if (gen == sessionGen) go(Screen.Login(site, request))
            } catch (e: LumusException) {
                if (gen == sessionGen) fail(e)
            }
        }
    }

    fun finishLogin(site: SiteInfo, request: LoginRequest, uri: String) {
        if (blocked()) return
        loginJob?.cancel()
        loginJob = null
        goBack()
        if (!validLoginCallback(uri, request.scheme, request.expected)) {
            say("Moodle chưa trả về phiên hợp lệ cho Lumus.")
            return
        }
        val entry = app.loginSync.prepare(site.key, site.name, uri, request.expected)
        // The first run ends on Hôm nay, which shows the deadlines arriving.
        if (state.value.screen == Screen.Connect) showTab(Tab.TODAY)
        say("Đang hoàn tất đăng nhập Courses ${site.name} ở nền…")
        viewModelScope.launch {
            var enqueued = false
            try {
                loginOpsLock.withLock {
                    if (!app.loginSync.isActive(site.key, entry.id)) {
                        return@withLock
                    }
                    try {
                        io { registerLogin(site.key, entry.id) }
                    } catch (e: LumusException) {
                        app.loginSync.failPrepared(entry, e.message ?: "Không đăng nhập được Courses ${site.name}.")
                        return@withLock
                    }
                    enqueued = app.loginSync.enqueuePrepared(entry)
                }
            } finally {
                if (!enqueued) {
                    app.loginSync.abandonPrepared(entry)
                }
            }
        }
    }

    private fun cancelActiveWork(includeGoogleAndPersonal: Boolean) {
        state.update { it.copy(incoming = null) }
        listOf(
            refreshJob, examJob, newsJob, newsMoreJob, searchJob, catalogJob, subjectJob,
            downloadJob, loginJob, submitJob,
        ).forEach { it?.cancel() }
        if (includeGoogleAndPersonal) {
            classroomRevision++
            classroomJob?.cancel()
            state.update { it.copy(classroomBusy = false) }
            listOf(calendarJob, googleJob, changesJob, remindJob).forEach { it?.cancel() }
        }
        closeSubmit(force = true)
    }

    suspend fun signOutAll(): String? {
        if (blocked()) return null
        sessionGen++
        cancelActiveWork(includeGoogleAndPersonal = true)
        return try {
            loginOpsLock.withLock {
                io {
                    coreSignOutAll()
                    app.loginSync.cancelAll()
                    WorkManager.getInstance(app).cancelUniqueWork("reminder-alarm")
                }
            }
            app.cookieAuthority.clearAllWebData()
            runCatching { NotificationManagerCompat.from(app).cancelAll() }
            io {
                inboxStore.pruneAccountNotices()
                ReminderAlarm.schedule(app)
            }
            loadNotices()
            clearClassroomScreens()
            state.update { it.copy(classroom = ClassroomData(), classroomError = "") }
            reloadProfile()
            readGoogle()
            null
        } catch (e: LumusException) {
            refresh()
            e.message ?: "Chưa xoá được."
        }
    }

    suspend fun wipeAll(): String? {
        if (blocked()) return null
        sessionGen++
        cancelActiveWork(includeGoogleAndPersonal = true)
        return try {
            loginOpsLock.withLock {
                io {
                    coreSignOutAndWipe()
                    app.sharedLog.delete()
                    app.loginSync.cancelAll()
                    WorkManager.getInstance(app).cancelUniqueWork("reminder-alarm")
                }
            }
            app.cookieAuthority.clearAllWebData()
            runCatching { NotificationManagerCompat.from(app).cancelAll() }
            io {
                inboxStore.clear()
                submitCacheRoot(app).deleteRecursively()
                ReminderAlarm.schedule(app)
            }
            app.resetAppearance()
            app.updates.reset()
            val (s, sites) = io { studies() to sites() }
            back.clear()
            reports.clear()
            state.value = UiState(studies = s, faculties = state.value.faculties, sites = sites, screen = Screen.Welcome, navDepth = 0)
            loadNotices()
            readGoogle()
            null
        } catch (e: LumusException) {
            refresh()
            e.message ?: "Chưa xoá được."
        }
    }

    suspend fun removeSubjectFiles(id: String): String? {
        if (blocked()) return null
        return try {
            io { removeDownloadedSubject(id) }
            refreshSubjects(false)
            null
        } catch (e: LumusException) {
            e.message ?: "Chưa xoá được."
        }
    }

    fun setSiteEnabled(site: SiteInfo, enabled: Boolean) = viewModelScope.launch {
        if (blocked()) return@launch
        if (site.enabled == enabled) return@launch
        val gen = ++sessionGen
        cancelActiveWork(includeGoogleAndPersonal = false)
        if (!enabled) app.loginSync.cancelSite(site.key)
        state.update { s ->
            s.copy(sites = s.sites.map { if (it.key == site.key) it.copy(enabled = enabled) else it })
        }
        try {
            loginOpsLock.withLock {
                io {
                    if (!enabled) cancelLogin(site.key)
                    coreSetSiteEnabled(site.key, enabled)
                }
            }
            if (gen != sessionGen) return@launch
            val freshSites = io { sites() }
            if (gen != sessionGen) return@launch
            state.update { it.copy(sites = freshSites) }
            io { ReminderAlarm.schedule(app) }
            reloadProfile()
            syncChanges()
        } catch (e: LumusException) {
            if (gen == sessionGen) {
                val freshSites = runCatching { io { sites() } }.getOrNull()
                if (freshSites != null) state.update { it.copy(sites = freshSites) }
                fail(e)
            }
        }
    }

    fun signOut(site: SiteInfo) = viewModelScope.launch {
        if (blocked()) return@launch
        val gen = ++sessionGen
        cancelActiveWork(includeGoogleAndPersonal = false)
        app.loginSync.cancelSite(site.key)
        try {
            loginOpsLock.withLock {
                io {
                    cancelLogin(site.key)
                    logout(site.key)
                    inboxStore.pruneAccountNotices(siteUrl = site.url)
                }
            }
            val cleared = app.cookieAuthority.clearCoursesSite(site.url)
            if (gen != sessionGen) return@launch
            io { ReminderAlarm.schedule(app) }
            loadNotices()
            val warning = if (!cleared) {
                "Chưa xoá hết cookie phiên Courses ${site.name}. Hãy xoá dữ liệu trình duyệt nếu còn phiên cũ."
            } else {
                null
            }
            if (warning != null) say(warning)
            reloadProfile(keepMessage = warning)
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }

    /** A submission just changed this deadline's state: show it in the list and the open detail. */
    fun submitStatus(d: Deadline, status: DeadlineStatus) {
        app.loginSync.noteStatusCommit(d.site, d.id, status)
        state.update { st ->
            fun upd(x: Deadline) = if (x.site == d.site && x.id == d.id) x.copy(status = status) else x
            val screen = st.screen
            st.copy(
                agenda = st.agenda?.let { a -> a.copy(items = a.items.map(::upd)) },
                screen = if (screen is Screen.Detail) Screen.Detail(upd(screen.item)) else screen,
            )
        }
    }

    fun openSubmit(d: Deadline) {
        if (blocked() || !canSubmit(d.site, d.quiz)) return
        val gen = sessionGen
        submitJob?.cancel()
        ioSubmitReset()
        state.update { it.copy(submit = SubmitSession(d)) }
        submitJob = viewModelScope.launch {
            try {
                val f = io { submitInspect(d.site, d.id) }
                if (gen != sessionGen) return@launch
                val info = f.info()
                state.update { s ->
                    s.copy(
                        submit = s.submit
                            ?.takeIf { it.deadline.site == d.site && it.deadline.id == d.id }
                            ?.copy(
                                form = f,
                                text = info.text.orEmpty(),
                                fitnhomKind = info.fitnhomInfo?.selectedKind,
                                fitnhomMembers = info.fitnhomInfo?.selectedMembers.orEmpty(),
                            ),
                    )
                }
            } catch (e: LumusException) {
                if (gen != sessionGen) return@launch
                state.update { s -> s.copy(submit = s.submit?.copy(error = e.message)) }
            }
        }
    }

    private fun ioSubmitReset() {
        val dir = submitCacheRoot(app)
        viewModelScope.launch(Dispatchers.IO) { dir.deleteRecursively() }
    }

    fun closeSubmit(force: Boolean = false) {
        if (!force && state.value.submit?.busy == true) return
        submitJob?.cancel()
        submitJob = null
        ioSubmitReset()
        state.update { it.copy(submit = null) }
    }

    fun setSubmitText(v: String) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        s.copy(submit = cur.copy(text = v, error = null))
    }

    fun applySubmitPreset() = state.update { s ->
        val cur = s.submit ?: return@update s
        val fit = cur.form?.info()?.fitnhomInfo ?: return@update s
        s.copy(submit = cur.applyPreset(fit))
    }

    fun setSubmitFitNhomKind(kind: FitNhomChoice) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        s.copy(
            submit = cur.copy(
                fitnhomKind = kind,
                fitnhomQuery = if (kind == FitNhomChoice.SOLO) "" else cur.fitnhomQuery,
                error = null,
            ),
        )
    }

    fun setSubmitFitNhomQuery(query: String) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        s.copy(submit = cur.copy(fitnhomQuery = query))
    }

    fun toggleSubmitFitNhomMember(id: ULong) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        val next = if (id in cur.fitnhomMembers) cur.fitnhomMembers - id else cur.fitnhomMembers + id
        s.copy(submit = cur.copy(fitnhomKind = FitNhomChoice.GROUP, fitnhomMembers = next, error = null))
    }

    fun toggleSubmitRemove(name: String) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        val next = if (name in cur.removed) cur.removed - name else cur.removed + name
        s.copy(submit = cur.copy(removed = next, error = null))
    }

    fun removeSubmitPicked(p: SubmitPicked) = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        s.copy(submit = cur.copy(picked = cur.picked - p, error = null))
    }

    fun backSubmitToCompose() = state.update { s ->
        val cur = s.submit ?: return@update s
        if (cur.busy) return@update s
        s.copy(submit = cur.copy(step = SubmitStep.Compose, error = null))
    }

    fun addSubmitFiles(uris: List<Uri>) {
        if (uris.isEmpty()) return
        val cur = state.value.submit ?: return
        if (cur.busy) return
        val startSlot = submitSlot
        submitSlot += uris.size
        val gen = sessionGen
        submitJob?.cancel()
        submitJob = viewModelScope.launch {
            state.update { s -> s.copy(submit = s.submit?.copy(busy = true, error = null)) }
            var oversizedOrFailed = false
            val copies = io {
                uris.mapIndexedNotNull { i, u ->
                    copySubmitPicked(app, u, startSlot + i) ?: run { oversizedOrFailed = true; null }
                }
            }
            if (gen != sessionGen) return@launch
            state.update { s ->
                val active = s.submit ?: return@update s
                val merged = active.picked.toMutableList()
                for (c in copies) {
                    if (merged.none { it.name.equals(c.name, true) }) merged += c
                }
                s.copy(
                    submit = active.copy(
                        picked = merged,
                        busy = false,
                        error = if (oversizedOrFailed) "Không đọc được một số tệp hoặc vượt quá 128 MiB." else active.error,
                    ),
                )
            }
        }
    }

    fun reviewSubmit(draft: Boolean) {
        val cur = state.value.submit ?: return
        val f = cur.form ?: return
        if (cur.busy) return
        val snapText = cur.text
        val snapPicked = cur.picked.toList()
        val snapRemoved = cur.removed.toList()
        val snapKind = cur.fitnhomKind
        val snapMembers = if (snapKind == FitNhomChoice.GROUP) cur.fitnhomMembers.distinct().sorted() else emptyList()
        val gen = sessionGen
        submitJob?.cancel()
        submitJob = viewModelScope.launch {
            state.update { s -> s.copy(submit = s.submit?.copy(busy = true, error = null)) }
            try {
                val r = io {
                    f.review(
                        snapText,
                        snapPicked.map { it.path },
                        snapRemoved,
                        draft,
                        snapKind,
                        snapMembers,
                    )
                }
                if (gen != sessionGen) return@launch
                state.update { s ->
                    val active = s.submit ?: return@update s
                    s.copy(
                        submit = active.copy(
                            step = SubmitStep.Review(r, draft, snapText, snapPicked, snapRemoved, snapKind, snapMembers),
                            busy = false,
                        ),
                    )
                }
            } catch (e: LumusException) {
                if (gen != sessionGen) return@launch
                state.update { s -> s.copy(submit = s.submit?.copy(error = e.message, busy = false)) }
            }
        }
    }

    fun sendSubmit(consent: SubmitConsent) {
        val cur = state.value.submit ?: return
        val step = cur.step as? SubmitStep.Review ?: return
        if (cur.busy) return
        val gen = sessionGen
        submitJob?.cancel()
        submitJob = viewModelScope.launch {
            state.update { s -> s.copy(submit = s.submit?.copy(busy = true, error = null)) }
            try {
                val out: SubmitOutcome = io { step.review.send(consent) }
                if (gen != sessionGen) return@launch
                out.status?.let { submitStatus(cur.deadline, it) }
                state.update { s -> s.copy(submit = s.submit?.copy(step = SubmitStep.Done(out), busy = false)) }
            } catch (e: LumusException) {
                if (gen != sessionGen) return@launch
                state.update { s -> s.copy(submit = s.submit?.copy(error = e.message, busy = false)) }
            }
        }
    }

    /** Shows the deadline a notification points at, or the notice list when it names none. */
    fun open(link: String) {
        if (sampling) exitSample()
        if (link.startsWith("personal-")) {
            val id = link.removePrefix("personal-").toULongOrNull()
            if (id != null) {
                val task = state.value.personal.firstOrNull { it.id == id }
                if (task != null) {
                    opening = null
                    go(Screen.Task(task))
                    return
                }
                opening = link
                go(Screen.Notices)
                val gen = sessionGen
                viewModelScope.launch {
                    loadNotices()
                    loadPersonal()
                    if (gen == sessionGen) reopen()
                }
                return
            }
        }
        val item = state.value.agenda?.items?.firstOrNull { it.page == link && link.isNotEmpty() }
        if (item != null) {
            opening = null
            state.value.inbox.items.filter { state.value.inbox.matches(it, link) }.maxByOrNull { it.at }?.let { noticeAction(NoticeAction.Read, it) }
            go(Screen.Detail(item))
            return
        }
        // The item may be newer than the saved list: show the notices, then upgrade to Detail in place once loaded.
        opening = link.ifEmpty { null }
        go(Screen.Notices)
        if (link.isNotEmpty()) {
            val gen = sessionGen
            viewModelScope.launch {
                loadNotices()
                val notice = state.value.inbox.items.filter { state.value.inbox.matches(it, link) }.maxByOrNull { it.at }
                val cached = io { cachedDeadline(link) }
                if (gen != sessionGen) return@launch
                val atInbox = state.value.screen == Screen.Notices || state.value.screen is Screen.Reader
                if (opening == link && atInbox && notice != null) {
                    if (cached == null) { readNotice(notice, keepOpening = true); return@launch }
                    noticeAction(NoticeAction.Read, notice)
                }
                if (cached != null && opening == link && (state.value.screen == Screen.Notices || state.value.screen is Screen.Reader)) {
                    opening = null
                    replaceScreen(Screen.Detail(cached))
                }
            }
        }
    }

    private fun reopen() {
        val link = opening ?: return
        val atInbox = state.value.screen == Screen.Notices || state.value.screen is Screen.Reader
        if (!atInbox) return
        if (link.startsWith("personal-")) {
            val id = link.removePrefix("personal-").toULongOrNull() ?: return
            val task = state.value.personal.firstOrNull { it.id == id } ?: return
            opening = null
            replaceScreen(Screen.Task(task))
            return
        }
        val item = state.value.agenda?.items?.firstOrNull { it.page == link } ?: return
        opening = null
        state.value.inbox.items.filter { state.value.inbox.matches(it, link) }.maxByOrNull { it.at }?.let { noticeAction(NoticeAction.Read, it) }
        replaceScreen(Screen.Detail(item))
    }

    private fun clearClassroomScreens() {
        fun belongs(screen: Screen) = (screen is Screen.Detail && screen.item.site == CLASSROOM) ||
            (screen is Screen.Reader && screen.notice.fromClassroom()) ||
            (screen is Screen.Subject && screen.info.id.startsWith("classroom:"))
        back.removeAll(::belongs)
        if (belongs(state.value.screen)) goBack()
        if (opening?.startsWith("https://classroom.google.com/") == true) opening = null
        state.update { s -> s.copy(navDepth = back.size,
            completed = s.completed.filterNotTo(mutableSetOf()) { it.startsWith("d:$CLASSROOM:") },
            agenda = s.agenda?.withClassroom(null)) }
    }

    private suspend fun readClassroom() {
        val revision = classroomRevision
        val gen = sessionGen
        val data = try {
            io { parseClassroom(classroomData()) to cachedDeadlines() }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            if (revision == classroomRevision && gen == sessionGen && !sampling)
                state.update { it.copy(classroomError = "Không đọc được dữ liệu Classroom trên máy.") }
            return
        }
        if (revision != classroomRevision || gen != sessionGen || sampling) return
        val (classes, cached) = data
        state.update { s ->
            val hasCourses = if (s.sites.isEmpty()) null else s.sites.any { it.enabled && it.signedIn }
            val agenda = mergeClassroomAgenda(s.agenda, cached, hasCourses, classes.email.isNotBlank())
            s.copy(classroom = classes, agenda = agenda)
        }
        if (state.value.subjects != null || state.value.tab == Tab.SUBJECTS) {
            refreshSubjects(false, gen)
            val currentOpen = state.value.screen as? Screen.Subject
            if (currentOpen != null && currentOpen.info.id.startsWith("classroom:") &&
                state.value.subjects?.subjects?.none { it.id == currentOpen.info.id } == true
            ) {
                goBack()
            }
        }
        reopen()
    }

    private fun classroomAction(disconnect: Boolean = false, action: () -> Unit) {
        if (sampling || startingSample || state.value.studies?.ready != true) return
        if (classroomJob?.isActive == true && !disconnect) return
        val revision = ++classroomRevision
        if (disconnect) classroomJob?.cancel()
        val gen = sessionGen
        state.update { it.copy(classroomBusy = true, classroomError = "") }
        classroomJob = viewModelScope.launch {
            try {
                io { action() }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val error = (e as? LumusException)?.message ?: "Không cập nhật được Classroom."
                if (revision == classroomRevision && gen == sessionGen && !sampling)
                    state.update { it.copy(classroomError = error) }
            } finally {
                if (revision == classroomRevision && !sampling) {
                    readClassroom()
                    if (disconnect && state.value.classroom.email.isBlank()) {
                        clearClassroomScreens()
                        loadNotices()
                    }
                    if (revision == classroomRevision) state.update { it.copy(classroomBusy = false) }
                    io { ReminderAlarm.schedule(app) }
                }
            }
        }
    }

    fun connectClassroom(token: String) {
        if (state.value.screen == Screen.Settings) classroomAction { classroomSync(token, true) }
    }

    fun refreshClassroom() {
        if (state.value.classroom.email.isNotBlank())
            classroomAction { syncClassroomAccount(app, force = true) }
    }

    fun classroomMode(id: String, mode: String) = classroomAction { coreClassroomMode(id, mode) }

    fun disconnectClassroom() {
        classroomAction(disconnect = true) {
            classroomDisconnect()
            inboxStore.pruneAccountNotices(classroomOnly = true)
            // Grouped and dismissed inbox entries cannot be identified by a link hash.
            val notifications = app.getSystemService(android.app.NotificationManager::class.java)
            notifications.activeNotifications.filter {
                it.notification.extras.getBoolean(CLASSROOM_NOTICE)
            }.forEach { notifications.cancel(it.tag, it.id) }
        }
    }

    private suspend fun readGoogle() {
        val gen = sessionGen
        runCatching { io { googleData() } }.onSuccess { data ->
            if (gen == sessionGen) state.update { it.copy(google = data) }
        }
    }

    fun google(cmd: String, token: String? = null) {
        if (blocked()) return
        if (state.value.googleBusy) return
        val gen = sessionGen
        val effective = if (cmd == "sync") "sync:force" else cmd
        state.update { it.copy(googleBusy = true, googleError = "") }
        googleJob = viewModelScope.launch {
            try {
                io { syncGoogle(app, effective, token) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (gen != sessionGen) return@launch
                val message = if (e is LumusException) e.message else null
                val error = message ?: "Chưa đồng bộ được. Kiểm tra kết nối và quyền Google Calendar."
                state.update { it.copy(googleError = error, message = error) }
            } finally {
                if (gen == sessionGen) {
                    readGoogle()
                    loadPersonal()
                    state.update { it.copy(googleBusy = false) }
                }
            }
        }
    }

    fun resume() {
        if (sampling) return
        if (state.value.studies?.ready != true) return
        viewModelScope.launch {
            loadNotices(); readGoogle(); loadPersonal()
            val revision = classroomRevision
            val gen = sessionGen
            val (freshSites, cached) = io { sites() to cachedDeadlines() }
            if (gen != sessionGen) return@launch
            state.update { s ->
                val nextAgenda = if (cached != null && (s.agenda == null || cached.synced > s.agenda.synced))
                    cached.withClassroom(s.agenda) else s.agenda
                if (freshSites != s.sites || nextAgenda !== s.agenda) s.copy(sites = freshSites, agenda = nextAgenda) else s
            }
            if (revision == classroomRevision && !state.value.classroomBusy) readClassroom()
        }
        syncChanges()
    }

    fun syncChanges(change: ChangeInfo? = null, action: ChangeAction? = null, due: String = ""): Job {
        val job = viewModelScope.launch {
            if (sampling) return@launch
            val gen = sessionGen
            changesLock.lock()
            try {
                if (gen != sessionGen) return@launch
                if (change != null) state.update { it.copy(applying = true) }
                val list = io { if (change != null && action != null) changeAction(change.id, action, due) else scanChanges() }
                if (gen != sessionGen) return@launch
                if (list != state.value.changes || change != null) {
                    state.update { it.copy(changes = list) }
                    if (change != null && (action == ChangeAction.UNDO || action == ChangeAction.DISMISS)) offerCorrection(change.correction())
                    loadPersonal()
                    loadLessons()
                    state.value.selectedDay?.let { showCalendar(it, force = true) }
                    val cached = io { cachedExams() }
                    if (gen == sessionGen) state.update { it.copy(exams = cached ?: it.exams?.copy(rows = emptyList(), hidden = emptyList())) }
                }
            } catch (e: LumusException) {
                if (gen == sessionGen) {
                    say(e.message ?: "Không cập nhật được lịch.")
                    if (change != null) syncChanges()
                }
            } finally {
                if (gen == sessionGen) state.update { it.copy(applying = false) }
                changesLock.unlock()
            }
        }
        changesJob = job
        return job
    }

    // Exams

    fun loadExams(refresh: Boolean) {
        if (sampling) return
        if (examJob?.isActive == true) return
        val gen = sessionGen
        examJob = viewModelScope.launch { refreshExams(refresh, gen) }
    }

    private suspend fun refreshExams(refresh: Boolean, gen: Long) {
        state.update { it.copy(examsLoading = true) }
        try {
            if (!refresh && state.value.exams == null) {
                val cached = io { cachedExams() }
                if (gen == sessionGen && cached != null) state.update { it.copy(exams = cached) }
            }
            val book = io { exams(refresh) }
            if (gen == sessionGen) state.update { it.copy(exams = book, examsLoading = false) }
        } catch (e: LumusException) {
            if (gen == sessionGen) {
                state.update { it.copy(examsLoading = false) }
                fail(e)
            }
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
        if (refresh) newsMoreJob?.cancel()
        val gen = sessionGen
        newsJob = viewModelScope.launch {
            state.update { it.copy(newsLoading = true, newsLoadingMore = false) }
            val cachedQuery = state.value.newsQuery
            if (state.value.news == null) {
                val cached = io { cachedNews(cachedQuery) }
                if (gen == sessionGen && cachedQuery == state.value.newsQuery && cached.posts.isNotEmpty()) {
                    state.update { it.copy(news = cached) }
                }
            }
            val book = fetchNews { query ->
                newsStream(refresh, query, object : NewsPreview {
                    override fun onPreview(book: NewsBook) {
                        // A child of this load, dispatched back to Main from the UniFFI callback.
                        launch {
                            if (gen == sessionGen && query == state.value.newsQuery && state.value.newsLoading) {
                                state.update { it.copy(news = book) }
                            }
                        }
                    }
                })
            }
            if (gen != sessionGen) return@launch
            state.update { it.copy(news = book, newsLoading = false) }
            syncChanges()
        }
    }

    fun moreNews() {
        if (blocked()) return
        val s = state.value
        val cur = s.news
        if (s.newsLoading || s.newsLoadingMore || newsMoreJob?.isActive == true) return
        if (cur == null || cur.end || cur.pages == 0u) return
        val gen = sessionGen
        newsMoreJob = viewModelScope.launch {
            state.update { it.copy(newsLoadingMore = true) }
            val book = fetchNews { newsMore(it) }
            if (gen != sessionGen) return@launch
            state.update { it.copy(news = book, newsLoadingMore = false) }
            syncChanges()
        }
    }

    private suspend fun fetchNews(fetch: (String) -> NewsBook): NewsBook {
        var query = state.value.newsQuery
        var book = io { fetch(query) }
        // A search can change again while reading the filtered cache.
        while (query != state.value.newsQuery) {
            query = state.value.newsQuery
            book = io { cachedNews(query) }
        }
        return book
    }

    fun searchNews(query: String) {
        state.update { it.copy(newsQuery = query) }
        if (sampling) {
            val sampleNews = samples?.news ?: return
            val key = searchKey(query)
            val matches: (uniffi.lumus_core.NewsPost) -> Boolean = { p ->
                key.isEmpty() || key in searchKey(p.title) || key in searchKey(p.topic)
            }
            state.update {
                it.copy(
                    news = sampleNews.copy(
                        posts = sampleNews.posts.filter(matches),
                        saved = sampleNews.saved.filter(matches),
                    ),
                )
            }
            return
        }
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

    /** A post was opened: it no longer shows as new. */
    fun opened(link: String) {
        fun List<uniffi.lumus_core.NewsPost>.seen() = map { if (it.link == link) it.copy(unread = false) else it }
        state.update { s -> s.copy(news = s.news?.let { it.copy(posts = it.posts.seen(), saved = it.saved.seen()) }) }
        if (!sampling) viewModelScope.launch { io { uniffi.lumus_core.newsOpened(link) } }
    }
    fun bookmark(link: String) = newsChange { newsBookmark(link) }
    fun ignore(link: String) = newsChange { newsIgnore(link) }

    fun remind(link: String) {
        if (blocked()) return
        val gen = sessionGen
        remindJob?.cancel()
        remindJob = viewModelScope.launch {
            try {
                val r = io { newsReminder(link) }
                if (gen != sessionGen) return@launch
                // One open date is picked for the student; a missing time is left for them, as on the desktop.
                val first = r.hints.filter { !it.expired }.singleOrNull()
                val due = first?.let { "${it.time} ${it.date}".trim() }.orEmpty()
                state.update { it.copy(scan = null) }
                go(Screen.Task(blankTask(due).copy(title = r.title, source = r.link, topic = r.title), r))
                // The article names no date: read its PDF attachments, with OCR for scans.
                if (r.hints.isEmpty()) scanAttachments(link, gen)
            } catch (e: LumusException) {
                if (gen == sessionGen) fail(e)
            }
        }
    }

    private suspend fun scanAttachments(link: String, gen: Long) = coroutineScope {
        state.update { it.copy(scan = Scan(link, "Đang kiểm tra tệp đính kèm…")) }
        val poll = launch {
            while (true) {
                delay(400)
                val text = io { newsScanProgress() }
                if (gen == sessionGen) state.update { s -> s.copy(scan = s.scan?.takeIf { it.link == link }?.copy(progress = text)) }
            }
        }
        val result = io { newsScan(link) }
        poll.cancel()
        if (gen == sessionGen) state.update { s ->
            s.copy(scan = s.scan?.takeIf { it.link == link }?.copy(progress = null, hints = result.hints, notice = result.notice))
        }
    }

    // Editing by hand

    /** Counts saved edits: only the latest one in the chat can be taken back. */
    internal var edits by androidx.compose.runtime.mutableStateOf(0)
        private set

    fun openEdit(id: String) = viewModelScope.launch {
        if (blocked()) return@launch
        val form = io { editForm(id) }
        if (form == null) say("Mục này không còn trong dữ liệu.")
        else state.update { it.copy(editing = Editing(form)) }
    }

    fun closeEdit() = state.update { it.copy(editing = null) }

    /** Saves the open form; returns the core's words when it cannot. */
    internal suspend fun saveEdit(form: EditForm): String? {
        val chat = state.value.editing?.chat
        // The sheet leaves the composition when it closes, so the work lives in the model.
        return viewModelScope.async {
            try {
                if (chat != null) {
                    val answer = io { commandSave(form) }
                    closeEdit()
                    take(chat, answer, null)
                } else {
                    val changed = io { editSave(form) }
                    closeEdit()
                    if (changed) {
                        val mine = ++edits
                        afterEdit()
                        // A later save owns the only undo there is.
                        offerUndo(Undo("Đã lưu", { if (mine == edits) undoEdit() }))
                    }
                }
                null
            } catch (e: LumusException) {
                e.message ?: "Chưa lưu được."
            }
        }.await()
    }

    internal fun undoEdit(turn: ChatTurn? = null) = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val undone = io { editUndo() }
            turn?.line = if (undone) "Đã hoàn tác" else "Chưa có gì để hoàn tác"
            turn?.saved = null
            if (undone) {
                edits++
                afterEdit()
            }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    /** Shows the new times everywhere, aims the next alarm and lets Google Calendar follow. */
    private suspend fun afterEdit() {
        val gen = sessionGen
        loadPersonal()
        loadLessons()
        state.value.selectedDay?.let { showCalendar(it, force = true) }
        val (book, cached) = io { runCatching { exams(false) }.getOrNull() to cachedDeadlines() }
        // A course may have been ended or opened again.
        val list = if (state.value.subjects != null) io { runCatching { subjects(false) }.getOrNull() } else null
        if (gen != sessionGen || sampling) return
        state.update { s -> s.copy(exams = book ?: s.exams, agenda = s.agenda?.retimed(cached), subjects = list ?: s.subjects) }
        syncChanges()
    }

    // Asking Lumus to do something

    internal fun converse(chat: LumusChat, question: String, about: About?, answer: () -> ChatTurn) {
        // The screen may start this late, when the sentence already has its answer.
        if (chat.busy || chat.sending != question) return
        val session = sessionGen
        val generation = chat.generation
        fun current() = session == sessionGen && generation == chat.generation
        chat.busy = true
        viewModelScope.launch {
            try {
                if (sampling) {
                    chat.reply(if (looksLikeCommand(question)) ChatTurn(question, SAMPLE_NOTE, emptyList()) else io { answer() })
                    return@launch
                }
                val idle = chat.open == null
                val heard = io {
                    // Nothing on screen waits, so nothing in the core should either; what was agreed to stays.
                    if (idle) commandIdle()
                    commandSay(question, about?.id.orEmpty())
                }
                if (!current()) return@launch
                if (heard is CommandAnswer.Question) {
                    val reply = io { answer() }
                    if (current()) chat.reply(reply)
                } else take(chat, heard, question)
            } catch (e: LumusException) {
                if (current()) chat.reply(ChatTurn(question, e.message ?: "Chưa đọc được dữ liệu. Hãy thử lại.", emptyList()))
            } finally {
                if (current()) chat.busy = false
            }
        }
    }

    private fun cardAction(chat: LumusChat, call: () -> CommandAnswer) {
        if (chat.busy || blocked()) return
        val session = sessionGen
        val generation = chat.generation
        fun current() = session == sessionGen && generation == chat.generation
        chat.busy = true
        viewModelScope.launch {
            try {
                val result = io { call() }
                if (current()) take(chat, result, null)
            } catch (e: LumusException) {
                if (current()) say(e.message ?: "Chưa làm được. Hãy thử lại.")
            } finally {
                if (current()) chat.busy = false
            }
        }
    }

    internal fun agreeCard(chat: LumusChat) = cardAction(chat) { commandAgree() }
    internal fun pickCard(chat: LumusChat, choice: Int) = cardAction(chat) { commandPick(choice.toUInt()) }

    internal fun dismissCard(chat: LumusChat) {
        if (chat.busy) return
        val turn = chat.open ?: return
        turn.card = null
        turn.line = DISMISSED
        // The other requests of the same sentence are still asked for.
        cardAction(chat) { commandDismiss().also { if (it !is CommandAnswer.Closed) turn.line = SKIPPED } }
    }

    internal fun editCard(chat: LumusChat) {
        val form = chat.open?.card?.form ?: return
        if (!blocked()) state.update { it.copy(editing = Editing(form, chat)) }
    }

    internal fun forgetChat(chat: LumusChat) {
        chat.reset()
        viewModelScope.launch { io { commandForget() } }
    }

    /** Draws what the core answered, then asks for the next request of the same sentence. */
    private suspend fun take(chat: LumusChat, answer: CommandAnswer, sentence: String?) {
        // A new line under the sentence, for what happens without a card.
        fun line(text: String) = chat.add(ChatTurn(sentence.orEmpty(), "", emptyList()).also { it.line = text }, sentence)
        val session = sessionGen
        val generation = chat.generation
        suspend fun next() {
            if (session != sessionGen || generation != chat.generation) return
            val result = io { commandNext() }
            if (session == sessionGen && generation == chat.generation) take(chat, result, null)
        }
        when (answer) {
            is CommandAnswer.Look -> chat.show(answer.card, sentence)
            is CommandAnswer.Saved -> {
                val undo = answer.text == "Đã hoàn tác" || answer.text == "Chưa có gì để hoàn tác"
                // Taking back an earlier save leaves the open card alone.
                val turn = if (undo) line(answer.text) else chat.settle(answer.text, sentence)
                edits++
                if (!undo) turn.saved = edits
                afterEdit()
                next()
            }
            CommandAnswer.Closed -> if (chat.open != null) chat.settle(DISMISSED, sentence) else if (sentence != null) line(DISMISSED)
            CommandAnswer.Question -> Unit
            is CommandAnswer.Open -> {
                line("Đã mở ${placeName(answer.place)}.")
                openPlace(answer.place)
                next()
            }
            is CommandAnswer.Dark -> {
                app.selectTheme(if (answer.dark) ThemeMode.Dark else ThemeMode.Light)
                line(if (answer.dark) "Đã chuyển sang chế độ tối." else "Đã chuyển sang chế độ sáng.")
                next()
            }
            is CommandAnswer.Submit -> {
                val item = state.value.agenda?.items?.firstOrNull { it.completionKey() == answer.key }
                if (item == null) line("Không tìm thấy bài này trong danh sách.")
                else {
                    line("Đã mở bài ${item.title}. Bạn tự xem lại và nộp nhé.")
                    go(Screen.Detail(item))
                    openSubmit(item)
                }
                next()
            }
            is CommandAnswer.Files -> {
                line("Đã mở tài liệu môn ${answer.course}.")
                val list = state.value.subjects ?: io { runCatching { subjects(false) }.getOrNull() }
                val subject = list?.subjects?.firstOrNull { !it.closed && subjectKey(it.name) == subjectKey(answer.course) }
                if (subject != null) openSubject(subject)
                else {
                    openTab(Tab.SUBJECTS)
                    search(answer.course)
                }
                next()
            }
            is CommandAnswer.News -> {
                line(if (answer.text.isBlank()) "Đã mở Tin trường." else "Đã tìm “${answer.text}” trong Tin trường.")
                openTab(Tab.NEWS)
                if (answer.text.isNotBlank()) search(answer.text)
                next()
            }
        }
    }

    // A tab opened from the chat keeps the chat behind it, for the back button.
    private fun openTab(tab: Tab) {
        go(Screen.Home)
        selectTab(tab)
    }

    private fun openPlace(place: CommandPlace) = when (place) {
        CommandPlace.TODAY -> openTab(Tab.TODAY)
        CommandPlace.CALENDAR -> openWeek()
        CommandPlace.DEADLINES -> openTab(Tab.DEADLINES)
        CommandPlace.EXAMS -> openExams()
        CommandPlace.NEWS -> openTab(Tab.NEWS)
        CommandPlace.COURSES -> openTab(Tab.SUBJECTS)
        CommandPlace.SETTINGS -> go(Screen.Settings)
    }

    // Launcher shortcuts

    fun shortcut(action: String) = state.update { it.copy(shortcut = action) }

    /** Runs once the app knows whether setup is done; before that it only opens the app. */
    fun runShortcut() {
        val action = state.value.shortcut ?: return
        state.update { it.copy(shortcut = null) }
        if (state.value.studies?.ready != true) return
        closeEdit()
        val screen = state.value.screen.let { if (it is Screen.Assistant && it.ask) it else Screen.Assistant(ask = true, about = (it as? Screen.Detail)?.item?.let(::aboutOf)) }
        screen.listen.value = action == MainActivity.ACTION_SAY
        go(screen)
    }

    // Sample data

    val sampling get() = state.value.sample

    /** True, with a note, while the sample data is shown: nothing is saved, sent or fetched then. */
    private fun blocked(): Boolean {
        if (sampling) say(SAMPLE_NOTE)
        return sampling
    }

    private var real: UiState? = null
    private var realBack: List<Screen> = emptyList()
    private var samples: uniffi.lumus_core.SampleData? = null

    /** Swaps the real screens for the sample set. */
    fun startSample() {
        if (sampling || startingSample) return
        startingSample = true
        classroomRevision++
        classroomJob?.cancel()
        listOf(
            refreshJob, examJob, newsJob, newsMoreJob, searchJob, catalogJob, subjectJob, calendarJob,
            googleJob, downloadJob, changesJob, remindJob, loginJob, submitJob,
        ).forEach { it?.cancel() }
        viewModelScope.launch {
            try {
                val d = io { sampleData() }
                val today = java.time.LocalDate.now().toString()
                val (ahead, names) = io { sampleLessons(today, LESSON_DAYS) to sampleTimetableSubjects(today) }
                val before = state.value
                real = before.copy(incoming = null, classroomBusy = false, loading = false, examsLoading = false, newsLoading = false, newsLoadingMore = false, subjectsLoading = false, subjectLoading = false)
                realBack = back.toList()
                back.clear()
                samples = d
                state.value = UiState(
                    sample = true, bootReady = true, incoming = before.incoming,
                    faculties = before.faculties, sites = d.sites,
                    studies = uniffi.lumus_core.StudiesInfo(before.faculties.firstOrNull()?.key, null, null, true),
                    agenda = d.deadlines, inbox = Inbox(d.notices), exams = d.exams, news = d.news, subjects = d.subjects,
                    portal = d.portal, twoCampuses = onTwoCampuses(ahead.flatMap { it.lessons }), lessonsAhead = ahead, termSubjects = names, todaySubjects = names,
                )
            } finally {
                startingSample = false
            }
        }
    }

    /** Debug scenes only change the in-memory sample. */
    fun prepareCapture(scene: String) {
        val data = samples ?: return
        val today = java.time.LocalDate.now()
        val day = java.time.format.DateTimeFormatter.ofPattern("dd/MM")
        val original = sampleLessons(today.toString(), LESSON_DAYS)
        val start = today.atStartOfDay(java.time.ZoneId.systemDefault()).toEpochSecond()
        val items = data.deadlines.items.mapNotNull { item ->
            when (item.title) {
                "Lab 05: Cây tìm kiếm nhị phân", "Cài đặt thuật toán A*" -> item
                "Truy vấn SQL nâng cao" -> item.copy(status = DeadlineStatus.OPEN)
                "Thiết kế lược đồ quan hệ" -> item.copy(title = "Đồ án cuối kỳ", due = start + 13 * 86400 - 60)
                "Thực hành phân tích gói tin với Wireshark" -> item.copy(title = "Phân tích gói tin Wireshark")
                "Quản lý bộ nhớ ảo" -> item.copy(due = start + 6 * 86400 - 60)
                else -> item.takeIf { scene == "late" }
            }
        }.sortedBy { it.due }
        val ahead = original.map { d ->
            d.copy(lessons = d.lessons.map {
                if (it.name != "Kỹ năng mềm") it
                else it.copy(room = "E202 (LT)", details = it.details.replace("E105", "E202"),
                    note = if (scene == "change" && d.date == today.toString()) "Đổi phòng" else "")
            })
        }.let { if (scene == "free") it.drop(1) else it }
        val deadlines = when (scene) {
            "free" -> items.filter { it.due >= start + 86400 }
            "late" -> items.map { if (it.title == "Báo cáo lập lịch CPU") it.copy(due = start - 7200) else it }
            "done" -> items.map { if (it == items.first()) it.copy(status = DeadlineStatus.SUBMITTED) else it }
            else -> items
        }
        val inbox = if (scene == "deadline") {
            val notice = data.notices.first().copy(kind = "Tin trường", body = "Nộp hồ sơ học bổng", content = "Nộp trước 17:00 ngày 30/12.", link = "")
            val group = uniffi.lumus_core.NoticeGroup("demo", "1", notice, listOf(notice), emptyList(), notice.content, "", "17:00 30/12/2026", emptyList())
            Inbox(listOf(notice), groups = mapOf(notice to group))
        } else {
            val n = data.notices.first()
            val messages = buildList {
                if (scene == "night") add(n.copy(at = start + 21 * 3600, kind = "Sắp đến hạn",
                    body = "Phân tích gói tin Wireshark\nMạng máy tính, 17:00 ngày 29/12"))
                add(n.copy(at = start + 12 * 3600 + 15 * 60, kind = "Tài liệu mới",
                    body = "Classroom, Chuong-1.pdf\nLập trình nâng cao", link = "https://classroom.google.com/c/sample",
                    content = "Chuong-1.pdf\nSlide chương 1"))
                add(n.copy(at = start + 9 * 3600, kind = "Đổi phòng", body = "Kỹ năng mềm đổi phòng\nHọc ở E202 thay cho E105"))
                add(n.copy(at = start + 8 * 3600, kind = "Bài tập mới", body = "Quản lý bộ nhớ ảo\nHệ điều hành, 23:59 ngày 02/01"))
            }
            Inbox(messages, read = messages.takeLast(2).toSet())
        }
        val changes = if (scene == "notice") sampleNotice() else if (scene == "change") listOf(
            ChangeInfo("capture-room", "Kỹ năng mềm\nĐổi phòng ngày ${today.format(day)} → E202 (LT)", "Lớp chuyển sang phòng E202.", "", true, false, ""),
            ChangeInfo("capture-makeup", "Cơ sở dữ liệu\nHọc bù ${today.plusDays(1).format(day)}, 13:00–15:30, F104 (LT)", "Học bù chiều mai tại F104.", "", false, false, ""),
        ) else emptyList()
        val exam = data.exams.rows.first().copy(at = start + 3 * 86400 + 450 * 60, place = "C32")
        val minutes = when (scene) {
            "running" -> 830
            "night" -> 1350
            else -> 740
        }
        val registration = data.news.posts.first()
        fun feePost(title: String, days: Int) = registration.copy(
            title = title, headline = title.removePrefix("Thông báo ").replaceFirstChar(Char::uppercaseChar), searchText = title, link = "sample-fees-$days",
            day = start - 86400L * days, topic = "Học phí & học bổng", due = null, group = if (days == 0) "Hôm nay" else "Tuần này",
        )
        val news = data.news.copy(posts = listOf(
            registration,
            feePost("Thời hạn đóng học phí học kỳ 1", 0),
            data.news.posts[1],
            feePost("Thông báo thu học phí học kỳ 2", 2),
        ) + data.news.posts.drop(2))
        val classroom = if (scene == "classroom") ClassroomData(
            email = "sinhvien@example.edu", at = start + 12 * 3600, missing = true,
            classes = listOf(ClassroomCourse("sample", "Lập trình nâng cao", "", "", "follow", true, emptyList())),
        ) else ClassroomData()
        state.update { ui ->
            if (!ui.sample) ui else ui.copy(news = news, editing = null, submit = null, inbox = inbox, captureLive = scene == "live", captureAt = start + minutes * 60,
                lessonsAhead = ahead, changes = changes, classroom = classroom, agenda = data.deadlines.copy(items = deadlines),
                exams = data.exams.copy(rows = listOf(exam)).takeUnless { scene in listOf("change", "free") })
        }
        showTab(when (scene) {
            "subjects", "subjects-rest", "subject", "subject-rest" -> Tab.SUBJECTS
            "news", "news-open", "news-reminder" -> Tab.NEWS
            "home" -> Tab.DEADLINES
            else -> Tab.TODAY
        })
        when (scene) {
            "calendar", "week" -> state.update { it.copy(tab = Tab.CALENDAR, week = ahead, selectedDay = today, month = scene == "calendar") }
            "inbox", "night", "deadline" -> go(Screen.Notices)
            "materials" -> go(Screen.Reader(inbox.items.first()))
            "detail" -> go(Screen.Detail(items.first()))
            "listening" -> go(Screen.Assistant(ask = true).apply { captureListening = true })
            "subject" -> openSubject(data.subjects.subjects.first())
            "subjects-rest", "subject-rest" -> {
                // One course waits for its exam's day, one for its time, one is over.
                val rest = data.subjects.subjects.mapIndexed { i, s -> s.copy(ended = i < 4, closed = i == 3) }
                val rows = rest.take(2).mapIndexed { i, s -> exam.copy(key = "rest$i", name = s.name, at = if (i == 0) start + 11 * 86400 + 30600 else null, mid = false) }
                state.update { it.copy(subjects = data.subjects.copy(subjects = rest), exams = data.exams.copy(rows = rows), lessonsAhead = emptyList()) }
                if (scene == "subject-rest") openSubject(rest[1])
            }
            "settings", "classroom" -> go(Screen.Settings)
            "exams" -> go(Screen.Exams)
            "news-open" -> go(Screen.Article(registration))
            "news-reminder" -> {
                val due = today.plusDays(7).format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy"))
                val hint = uniffi.lumus_core.DeadlineHint(due, "17:00", "trước 17:00 ngày $due", false, null, null)
                val reminder = NewsReminder(registration.title, registration.link, listOf(hint))
                val task = blankTask("17:00 $due").copy(title = registration.title, source = registration.link, topic = registration.title)
                go(Screen.Task(task, reminder))
            }
            "scan-empty" -> go(Screen.Assistant())
            "scan-result" -> go(Screen.Assistant(initial = "Cơ sở dữ liệu: nộp phiếu chọn đề tài trước 11:00 ngày 06/01/2027.").apply {
                posted.value = "28/12/2026"
            })
            "chat-fees", "chat-follow" -> {
                val screen = Screen.Assistant(ask = true)
                screen.chat.send("Có tin học phí tuần này?")
                go(screen)
                if (scene == "chat-follow") viewModelScope.launch {
                    while (state.value.screen === screen && screen.chat.sending != null) delay(50)
                    if (state.value.screen === screen) screen.chat.send("Còn tuần trước?")
                }
            }
            "submit-check" -> {
                val task = items.first().copy(description = "Nộp mã nguồn C++ và báo cáo PDF.")
                val file = java.io.File(app.cacheDir, "Lab05.cpp")
                file.writeText("struct Node { int key; Node *left, *right; };\n")
                val picked = SubmitPicked(file.name, file.path)
                val session = SubmitSession(task, uniffi.lumus_core.sampleSubmit(), picked = listOf(picked))
                state.update { it.copy(submit = session) }
                reviewSubmit(false)
            }
            "chat" -> go(Screen.Assistant(ask = true).apply { chat.send("Mai học gì?") })
            "edit-lesson", "edit-exam", "edit-deadline" -> state.update { it.copy(editing = Editing(sampleForm(scene, data))) }
            "command-card", "command-ask", "command-done" -> go(Screen.Assistant(ask = true).apply { sampleChat(chat, scene) })
            "guide-chat" -> go(GuideScreen.Article(10))
            "guide-google" -> go(GuideScreen.Article(6))
        }
    }

    /** Back to the real state, as it was. */
    fun exitSample() {
        val before = real ?: return
        listOf(newsJob, newsMoreJob, searchJob, calendarJob).forEach { it?.cancel() }
        real = null
        samples = null
        back.clear()
        back.addAll(realBack)
        state.value = before.copy(navDepth = back.size)
        if (before.studies?.ready == true) viewModelScope.launch { readClassroom() }
    }

    // Timetable

    private suspend fun loadLessons() {
        val from = java.time.LocalDate.now()
        if (sampling) return
        val gen = sessionGen
        // Match timetableSubjects' term window. The core returns at most 62 days per call.
        val (info, term, names) = io {
            val portal = portalInfo()
            val days = if (portal.fetched == 0L) emptyList() else
                lessons(from.minusDays(45).toString(), 45u) + lessons(from.toString(), 46u)
            Triple(portal, days, timetableSubjects(from.toString()))
        }
        val ahead = term.drop(45).take(LESSON_DAYS.toInt())
        if (gen != sessionGen || sampling) return
        val twoCampuses = onTwoCampuses(term.flatMap { it.lessons })
        app.twoCampuses = twoCampuses
        state.update {
            it.copy(portal = info, twoCampuses = twoCampuses, lessonsAhead = ahead, todaySubjects = names,
                termSubjects = if (it.selectedDay == null || it.selectedDay == from) names else it.termSubjects)
        }
    }

    fun openWeek(day: java.time.LocalDate = java.time.LocalDate.now()) {
        go(Screen.Week)
        showCalendar(day)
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
            val start = range.first().toString()
            val count = range.size.toUInt()
            val (days, names) = io {
                if (previous.sample) sampleLessons(start, count) to sampleTimetableSubjects(day.toString())
                else lessons(start, count) to timetableSubjects(day.toString())
            }
            state.update { it.copy(week = days, termSubjects = names) }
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
            val gen = sessionGen
            val list = io { personalTasks() }
            if (gen != sessionGen) return
            state.update { it.copy(personal = list) }
        } catch (e: LumusException) {
            fail(e)
        }
        // Tasks, deadlines or alert hours may have moved: aim the exact alarm at the new nearest mark.
        io { ReminderAlarm.schedule(getApplication()) }
    }

    fun receiveShare(data: Screen.Assistant) {
        state.update { it.copy(incoming = data) }
    }

    fun openIncoming() {
        val data = state.value.incoming ?: return
        state.update { it.copy(incoming = null) }
        go(data)
    }

    /** Most work is due at the end of a day; outside the list of [today] the day is left to the student. */
    fun newTask(today: Boolean = false) {
        if (blocked()) return
        val day = if (today) java.time.LocalDate.now().format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy")) else ""
        go(Screen.Task(blankTask("23:59 $day")))
    }

    fun editTask(id: ULong) {
        state.value.personal.firstOrNull { it.id == id }?.let { go(Screen.Task(it)) }
    }

    suspend fun saveTask(task: PersonalTask, suggestion: Correction?): Boolean = if (blocked()) false else try {
        val gen = sessionGen
        val id = io { personalSave(task) }
        if (gen == sessionGen && suggestion != null) {
            state.update { it.copy(taskSuggestions = it.taskSuggestions + (id to suggestion)) }
        }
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
            val report = state.value.personal.firstOrNull { it.id == id }?.correction(state.value)
            io { personalDelete(id) }
            state.update { it.copy(taskSuggestions = it.taskSuggestions - id) }
            loadPersonal()
            syncChanges()
            goBack()
            if (report != null) offerCorrection(report)
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun markComplete(key: String, done: Boolean): Job = viewModelScope.launch {
        val preview = state.value.captureLive
        if (!preview && blocked()) return@launch
        if (done == (key in state.value.completed)) return@launch
        val gen = sessionGen
        try {
            if (!preview) io { setCompleted(key, done) }
            if (sessionGen != gen || sampling != preview) return@launch
            state.update { it.copy(completed = if (done) it.completed + key else it.completed - key) }
            if (done && key.startsWith("d:")) offerUndo(Undo("Đã đánh dấu nộp bài", { markComplete(key, false) }, task = key))
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun setDone(id: ULong, done: Boolean): Job = viewModelScope.launch {
        if (blocked()) return@launch
        try {
            val gen = sessionGen
            io { personalDone(id, done) }
            loadPersonal()
            if (gen != sessionGen || sampling) return@launch
            if (done && state.value.personal.any { it.id == id && it.done }) {
                offerUndo(Undo("Đã xong", { setDone(id, false) }, task = id.toString()))
            }
            syncChanges()
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Notification settings

    fun loadAlerts() = viewModelScope.launch {
        alertLock.lock()
        try {
            val s = io { alertSettings() }
            state.update { it.copy(alerts = s) }
        } catch (e: LumusException) {
            fail(e)
        } finally {
            alertLock.unlock()
        }
    }

    // Keep typing responsive, but commit snapshots in the order they were edited.
    fun saveAlerts(s: AlertSettings) = viewModelScope.launch {
        if (blocked()) return@launch
        val gen = sessionGen
        state.update { it.copy(alerts = s) }
        alertLock.lock()
        try {
            if (gen != sessionGen) return@launch
            io { saveAlertSettings(s) }
        } catch (e: LumusException) {
            fail(e)
            if (state.value.alerts === s) loadAlerts()
            return@launch
        } finally {
            alertLock.unlock()
        }
        io { ReminderAlarm.schedule(getApplication()) }
        syncChanges()
    }

    fun preset(mode: AlertMode) = viewModelScope.launch {
        if (blocked()) return@launch
        val current = state.value.alerts ?: return@launch
        try {
            val next = io { alertPreset(current, mode) }
            if (state.value.alerts === current) saveAlerts(next)
        } catch (e: LumusException) {
            fail(e)
        }
    }

    // Courses

    fun loadSubjects(online: Boolean) {
        if (sampling) return
        if (catalogJob?.isActive == true) return
        val gen = sessionGen
        catalogJob = viewModelScope.launch { refreshSubjects(online, gen) }
    }

    private suspend fun refreshSubjects(online: Boolean, gen: Long = sessionGen) {
        state.update { it.copy(subjectsLoading = true) }
        try {
            if (online && state.value.subjects == null) {
                val cached = io { subjects(false) }
                if (gen == sessionGen && cached.subjects.isNotEmpty()) state.update { it.copy(subjects = cached) }
            }
            val list = io { subjects(online) }
            if (gen == sessionGen) state.update { it.copy(subjects = list, subjectsLoading = false) }
        } catch (e: LumusException) {
            if (gen == sessionGen) {
                state.update { it.copy(subjectsLoading = false) }
                fail(e)
            }
        }
    }

    val progress = app.progress

    fun setEnded(info: SubjectInfo) = mark { subjectSetEnded(info.id, !info.ended) }
    fun closeSubject(info: SubjectInfo) = mark { subjectClose(info.id) }

    private fun mark(save: () -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
        val gen = sessionGen
        try {
            io { save() }
            if (gen != sessionGen) return@launch
            loadLessons()
            state.value.selectedDay?.let { showCalendar(it, force = true) }
            refreshSubjects(false, gen)
        } catch (e: LumusException) { if (gen == sessionGen) fail(e) }
    }

    fun schoolDocument(curriculum: Boolean, open: (String) -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
        if (state.value.pdfLoading) return@launch
        val gen = sessionGen
        state.update { it.copy(pdfLoading = true) }
        try {
            val path = io { schoolPdf(curriculum) }
            val here = if (curriculum) state.value.screen == Screen.Home && state.value.tab == Tab.SUBJECTS else state.value.screen == Screen.Exams
            if (gen == sessionGen && here) open(path)
        } catch (e: LumusException) { if (gen == sessionGen) fail(e) }
        finally { if (gen == sessionGen) state.update { it.copy(pdfLoading = false) } }
    }

    fun timetableDocument(open: (String) -> Unit) = viewModelScope.launch {
        if (blocked()) return@launch
        if (state.value.pdfLoading) return@launch
        val gen = sessionGen
        val screen = state.value.screen
        val tab = state.value.tab
        state.update { it.copy(pdfLoading = true) }
        try {
            val path = io { schoolTimetablePdf() }
            if (gen == sessionGen && state.value.screen == screen && (screen != Screen.Home || state.value.tab == tab)) open(path)
        } catch (e: LumusException) { if (gen == sessionGen) fail(e) }
        finally { if (gen == sessionGen) state.update { it.copy(pdfLoading = false) } }
    }

    // Course cards follow what the background pass found and what was just opened.
    private suspend fun refreshNewItems() {
        if (sampling || state.value.subjects == null) return
        val counts = io { subjectNewItems() }
        state.update { s ->
            s.copy(subjects = s.subjects?.let { list ->
                list.copy(subjects = list.subjects.map { it.copy(newItems = counts[it.id] ?: it.newItems) })
            })
        }
    }

    /** A notice about a whole course opens it here; one that is not listed opens in the browser. */
    fun openCourse(link: String, elsewhere: (String) -> Unit) = viewModelScope.launch {
        fun find() = state.value.subjects?.subjects?.firstOrNull { link in it.pages }
        val from = state.value.screen
        if (find() == null && !sampling) {
            catalogJob?.join()
            if (find() == null) refreshSubjects(true)
        }
        // The student moved on while the list loaded.
        if (state.value.screen != from) return@launch
        find()?.let(::openSubject) ?: elsewhere(link)
    }

    fun chooseTerm(term: String?) = state.update { it.copy(subjectTerm = term) }

    fun openSubject(info: SubjectInfo) {
        go(Screen.Subject(info))
        loadSubjectDetail(info)
    }

    private fun loadSubjectDetail(info: SubjectInfo) {
        if (sampling) {
            state.update { it.copy(subject = samples?.details?.firstOrNull { d -> d.id == info.id }, subjectLoading = false) }
            return
        }
        val gen = sessionGen
        state.update { it.copy(subject = null, subjectLoading = true) }
        subjectJob?.cancel()
        subjectJob = viewModelScope.launch {
            try {
                val detail = io { subjectDetail(info.id) }
                if (gen != sessionGen) return@launch
                state.update { it.copy(subject = detail, subjectLoading = false) }
                refreshNewItems()
                if (detail.sources.any { !it.classroom }) {
                    val contacts = io { subjectContacts(info.id) }
                    if (gen != sessionGen) return@launch
                    state.update { ui ->
                        ui.copy(subject = ui.subject?.copy(teachers = contacts.teachers, errors = contacts.errors))
                    }
                }
            } catch (e: LumusException) {
                if (gen == sessionGen) {
                    state.update { it.copy(subjectLoading = false) }
                    fail(e)
                }
            }
        }
    }

    fun mergeSubject(subjectId: String, targetId: String) = viewModelScope.launch {
        if (blocked()) return@launch
        val gen = sessionGen
        try {
            val newId = io { subjectMerge(subjectId, targetId) }
            if (gen != sessionGen) return@launch
            val list = io { subjects(false) }
            if (gen != sessionGen) return@launch
            state.update { it.copy(subjects = list) }
            val updated = list.subjects.firstOrNull { it.id == newId }
            if (updated != null) {
                replaceScreen(Screen.Subject(updated))
                loadSubjectDetail(updated)
            } else {
                goBack()
            }
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }

    fun splitSubject(subjectId: String, sourceKey: String) = viewModelScope.launch {
        if (blocked()) return@launch
        val gen = sessionGen
        try {
            val nextId = io { subjectSplit(subjectId, sourceKey) }
            if (gen != sessionGen) return@launch
            val list = io { subjects(false) }
            if (gen != sessionGen) return@launch
            state.update { it.copy(subjects = list) }
            val updated = list.subjects.firstOrNull { it.id == nextId }
            if (updated != null) {
                replaceScreen(Screen.Subject(updated))
                loadSubjectDetail(updated)
            } else {
                goBack()
            }
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }

    /** Downloads a document unless it is already on the phone, then hands back its path. */
    fun download(index: UInt, open: (String) -> Unit) {
        if (blocked()) return
        if (state.value.downloading != null) return
        val id = state.value.subject?.id ?: return
        val gen = sessionGen
        downloadJob = viewModelScope.launch {
            state.update { it.copy(downloading = id to index) }
            try {
                val detail = io { subjectDownload(id, index) }
                if (gen != sessionGen) return@launch
                if ((state.value.screen as? Screen.Subject)?.info?.id != id) return@launch
                state.update { it.copy(subject = detail) }
                refreshSubjects(false, gen)
                detail.docs.firstOrNull { it.index == index }?.path?.let(open)
            } catch (e: LumusException) {
                if (gen == sessionGen) fail(e)
            } finally {
                progress.value = null
                if (gen == sessionGen) state.update { it.copy(downloading = null) }
            }
        }
    }

    fun removeDoc(index: UInt) = viewModelScope.launch {
        if (blocked()) return@launch
        val id = state.value.subject?.id ?: return@launch
        val gen = sessionGen
        try {
            val detail = io { subjectRemove(id, index) }
            if (gen != sessionGen) return@launch
            state.update { it.copy(subject = detail) }
            refreshSubjects(false, gen)
        } catch (e: LumusException) {
            if (gen == sessionGen) fail(e)
        }
    }
}
