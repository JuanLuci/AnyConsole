package com.anyconsole.shell.store

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.anyconsole.core.pkg.CoreManifest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Estado da loja de cores (versão GitHub) pra tela: catálogo, o que está
 * instalado e o progresso de cada download. As ações rodam em IO e avisam
 * [onChanged] quando a lista de cores do aparelho muda.
 */
class StoreState(private val context: Context, private val scope: CoroutineScope, private val onChanged: () -> Unit) {

    sealed interface Catalog {
        data object Loading : Catalog
        data class Failed(val message: String) : Catalog
        /** Não há catálogo publicado no endereço (404): a loja ainda não está no ar. */
        data object Unpublished : Catalog
        data class Ready(val catalog: CoreCatalog) : Catalog
    }

    /** O que um core do catálogo está mostrando. */
    sealed interface Status {
        data object Available : Status
        data object Installed : Status
        data object Update : Status
        /** 0..1, ou null enquanto não se sabe o tamanho. */
        data class Downloading(val fraction: Float?) : Status
        data class Failed(val message: String) : Status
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
                if (e.code == 404) Catalog.Unpublished else Catalog.Failed(e.message ?: e.toString())
            } catch (e: Exception) {
                Catalog.Failed(e.message ?: e.toString())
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
                            // Atualiza a tela de 1 em 1 %, não a cada bloco.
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
                busy[e.id] = Status.Failed(ex.message ?: ex.toString())
            }
        }
    }

    fun remove(id: String) {
        scope.launch {
            withContext(Dispatchers.IO) { CoreStore.remove(context, id) }
            busy.remove(id)
            installed = withContext(Dispatchers.IO) { CoreStore.installed(context) }
            onChanged()
        }
    }
}
