package com.anyconsole.shell.store

import android.content.Context
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.anyconsole.core.pkg.CoreManifest
import com.anyconsole.shell.errors.Failure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Core store state (GitHub build) for the screen: catalog, what is
 * installed and the progress of each download. The actions run on IO and notify
 * [onChanged] when the device's core list changes.
 */
class StoreState(private val context: Context, private val scope: CoroutineScope, private val onChanged: () -> Unit) {

    sealed interface Catalog {
        data object Loading : Catalog
        data class Failed(val failure: Failure) : Catalog
        /** No catalog published at the URL (404): the store isn't live yet. */
        data object Unpublished : Catalog
        data class Ready(val catalog: CoreCatalog) : Catalog
    }

    /** What a catalog core is showing. */
    sealed interface Status {
        data object Available : Status
        data object Installed : Status
        data object Update : Status
        /** 0..1, or null while the size is unknown. */
        data class Downloading(val fraction: Float?) : Status
        data class Failed(val failure: Failure) : Status
    }

    var catalog: Catalog by mutableStateOf(Catalog.Loading)
        private set

    var installed: List<CoreManifest> by mutableStateOf(emptyList())
        private set

    private val busy = mutableStateMapOf<String, Status>()

    fun status(e: CoreCatalog.Entry): Status {
        busy[e.id]?.let { return it }
        val have = installed.firstOrNull { it.id == e.id } ?: return Status.Available
        return if (have.version != e.version) Status.Update else Status.Installed
    }

    fun refresh() {
        catalog = Catalog.Loading
        scope.launch {
            installed = withContext(Dispatchers.IO) { CoreStore.installed(context) }
            catalog = try {
                Catalog.Ready(withContext(Dispatchers.IO) { CoreStore.fetchCatalog() })
            } catch (e: CoreStore.HttpError) {
                if (e.code == 404) Catalog.Unpublished else failed(e)
            } catch (e: Exception) {
                failed(e)
            }
        }
    }

    fun install(e: CoreCatalog.Entry) {
        if (busy[e.id] is Status.Downloading) return
        busy[e.id] = Status.Downloading(null)
        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    var last = -1
                    CoreStore.install(context, e) { done, total ->
                        if (total > 0) {
                            // Updates the screen every 1 %, not on every block.
                            val pct = (done * 100 / total).toInt()
                            if (pct != last) {
                                last = pct
                                busy[e.id] = Status.Downloading(pct / 100f)
                            }
                        }
                    }
                }
                busy.remove(e.id)
                installed = withContext(Dispatchers.IO) { CoreStore.installed(context) }
                onChanged()
            } catch (ex: Exception) {
                Log.w(TAG, "Installing ${e.id} failed", ex)
                busy[e.id] = Status.Failed(Failure.of(ex))
            }
        }
    }

    private fun failed(e: Exception): Catalog {
        Log.w(TAG, "The catalog did not load", e)
        return Catalog.Failed(Failure.of(e))
    }

    fun remove(id: String) {
        scope.launch {
            withContext(Dispatchers.IO) { CoreStore.remove(context, id) }
            busy.remove(id)
            installed = withContext(Dispatchers.IO) { CoreStore.installed(context) }
            onChanged()
        }
    }

    private companion object {
        const val TAG = "StoreState"
    }
}
