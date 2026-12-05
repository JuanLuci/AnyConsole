package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo

/** Qual core abre qual arquivo, pela extensão declarada em META_EXTENSIONS. */
object CoreMatch {

    private const val ANY = "*"

    fun extensionOf(fileName: String): String = fileName.substringAfterLast('.', "").lowercase()

    /**
     * Cores que abrem o arquivo. Os que declaram a extensão vêm antes e, se
     * houver algum, os genéricos ("*") ficam de fora.
     */
    fun candidates(fileName: String, cores: List<CoreInfo>): List<CoreInfo> {
        val ext = extensionOf(fileName)
        val exact = if (ext.isEmpty()) emptyList() else cores.filter { ext in it.extensions }
        return exact.ifEmpty { cores.filter { ANY in it.extensions } }
    }

    /**
     * Core pra abrir [game] agora. Fica com o core gravado enquanto ele for
     * uma boa escolha. Se ele foi desinstalado, ou se era um genérico e agora
     * existe um core específico pra extensão, troca pelo melhor candidato.
     */
    fun resolve(game: Game, cores: List<CoreInfo>): CoreInfo? {
        val candidates = candidates(game.fileName, cores)
        return candidates.firstOrNull { it.id == game.coreId } ?: candidates.firstOrNull()
    }
}
