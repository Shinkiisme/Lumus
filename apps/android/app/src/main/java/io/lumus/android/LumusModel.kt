package io.lumus.android

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.LoginRequest
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.StatusRequest
import uniffi.lumus_core.StudiesInfo
import uniffi.lumus_core.beginLogin
import uniffi.lumus_core.cachedDeadlines
import uniffi.lumus_core.deadlines
import uniffi.lumus_core.faculties
import uniffi.lumus_core.finishLogin
import uniffi.lumus_core.logout
import uniffi.lumus_core.notices
import uniffi.lumus_core.saveStudies
import uniffi.lumus_core.sites
import uniffi.lumus_core.statuses
import uniffi.lumus_core.studies

sealed interface Screen {
    data object Setup : Screen
    data object Home : Screen
    data object Notices : Screen
    data object Settings : Screen
    data class Detail(val item: Deadline) : Screen
    data class Login(val site: SiteInfo, val request: LoginRequest) : Screen
}

data class UiState(
    val screen: Screen = Screen.Home,
    val studies: StudiesInfo? = null,
    val faculties: List<FacultyInfo> = emptyList(),
    val sites: List<SiteInfo> = emptyList(),
    val agenda: Deadlines? = null,
    val notices: List<NoticeInfo> = emptyList(),
    val loading: Boolean = false,
    val message: String? = null,
)

class LumusModel : ViewModel() {
    private val state = MutableStateFlow(UiState())
    val ui: StateFlow<UiState> = state
    // A notification can arrive before the first list is loaded.
    private var opening: String? = null
    private val back = ArrayDeque<Screen>()

    init {
        viewModelScope.launch {
            val (s, f, cached) = io { Triple(studies(), faculties(), cachedDeadlines()) }
            // Keep a screen a notification already opened; only an unfinished setup takes over.
            state.update { it.copy(studies = s, faculties = f, agenda = cached, screen = if (s.ready) it.screen else Screen.Setup) }
            if (s.ready) refresh()
        }
    }

    private suspend fun <T> io(block: () -> T): T = withContext(Dispatchers.IO) { block() }

    private fun fail(e: Exception) {
        state.update { it.copy(loading = false, message = e.message ?: "Đã xảy ra lỗi.") }
    }

    fun dismissMessage() = state.update { it.copy(message = null) }

    fun go(screen: Screen) {
        back.addLast(state.value.screen)
        state.update { it.copy(screen = screen) }
        if (screen == Screen.Notices) viewModelScope.launch {
            val list = io { notices() }
            state.update { it.copy(notices = list) }
        }
    }

    /** Returns false when there is nothing to go back to, so the activity can close. */
    fun goBack(): Boolean {
        val previous = back.removeLastOrNull() ?: return false
        state.update { it.copy(screen = previous) }
        return true
    }

    fun saveChoice(faculty: String, major: String?, program: String?) = viewModelScope.launch {
        try {
            val s = io {
                saveStudies(faculty, major, program)
                studies()
            }
            back.clear()
            state.update { it.copy(studies = s, screen = if (s.ready) Screen.Home else Screen.Setup) }
            if (s.ready) refresh() else state.update { it.copy(message = "Chọn chương trình đào tạo để biết trang Courses của bạn.") }
        } catch (e: LumusException) {
            fail(e)
        }
    }

    fun refresh() = viewModelScope.launch {
        state.update { it.copy(loading = true) }
        try {
            val list = io { sites() }
            state.update { it.copy(sites = list) }
            if (list.none { it.signedIn }) {
                state.update { it.copy(loading = false) }
                return@launch
            }
            val loaded = io { deadlines() }
            val failed = loaded.failures.joinToString("\n") { f ->
                "${list.firstOrNull { it.key == f.site }?.name ?: f.site}: ${f.message}"
            }
            state.update {
                it.copy(
                    agenda = loaded,
                    loading = false,
                    message = failed.ifEmpty { null },
                )
            }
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
            state.update { it.copy(message = "Đã đăng nhập Courses ${site.name}.") }
            refresh()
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
}
