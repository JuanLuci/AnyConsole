package com.anyconsole.shell.touch

import org.json.JSONObject

/**
 * O que o usuário mudou num controle da tela: deslocamento (fração da largura
 * e da altura, pra servir em outra tela do mesmo formato) e tamanho.
 */
data class ControlEdit(val dx: Float = 0f, val dy: Float = 0f, val scale: Float = 1f)

/**
 * Como um controle da tela age, escolhido na edição. Vale pro console nas
 * duas orientações ([TouchSettings.modes]).
 * - [turbo]: aperta e solta sozinho enquanto o dedo está no botão;
 * - [toggle]: um toque aperta, outro solta (segurar a mira sem dedo);
 * - [aim]: o dedo que aperta também mira ao arrastar (atirar e mirar juntos);
 * - [hidden]: some da tela (na edição aparece apagado, pra voltar).
 */
data class ControlMode(
    val turbo: Boolean = false,
    val toggle: Boolean = false,
    val aim: Boolean = false,
    val hidden: Boolean = false,
)

/** Layout editado: mudanças por controle, por console e orientação ([TouchSettings]). */
object TouchEdits {

    const val MIN_SCALE = 0.5f
    const val MAX_SCALE = 2f

    /** Identidade estável de um controle dentro do layout de um console. */
    fun key(c: TouchLayout.Control): String = "${c.kind}:${c.label}:${c.bits}:${c.stick}"

    /** O menu não muda: é por onde se sai da edição. */
    fun editable(c: TouchLayout.Control) = c.kind != TouchLayout.Kind.MENU

    /** O layout padrão com as mudanças; o centro nunca sai da tela. */
    fun apply(controls: List<TouchLayout.Control>, edits: Map<String, ControlEdit>, w: Float, h: Float) =
        controls.map { c ->
            val e = edits[key(c)]?.takeIf { editable(c) } ?: return@map c
            val s = e.scale.coerceIn(MIN_SCALE, MAX_SCALE)
            c.copy(
                cx = (c.cx + e.dx * w).coerceIn(0f, w),
                cy = (c.cy + e.dy * h).coerceIn(0f, h),
                r = c.r * s,
                halfH = c.halfH * s,
            )
        }

    fun encode(edits: Map<String, ControlEdit>): String = JSONObject().apply {
        for ((k, e) in edits) {
            if (e == ControlEdit()) continue
            put(k, JSONObject().put("dx", e.dx.toDouble()).put("dy", e.dy.toDouble()).put("s", e.scale.toDouble()))
        }
    }.toString()

    /** Turbo, travar e mirar são só pra botões; esconder, pra tudo que dá pra editar. */
    fun hasButtonModes(c: TouchLayout.Control) =
        (c.kind == TouchLayout.Kind.ROUND || c.kind == TouchLayout.Kind.PILL) && c.bits != 0

    fun encodeModes(modes: Map<String, ControlMode>): String = JSONObject().apply {
        for ((k, m) in modes) {
            if (m == ControlMode()) continue
            put(k, JSONObject().put("turbo", m.turbo).put("toggle", m.toggle).put("aim", m.aim).put("hidden", m.hidden))
        }
    }.toString()

    fun decodeModes(text: String?): Map<String, ControlMode> = runCatching {
        val o = JSONObject(text ?: return emptyMap())
        o.keys().asSequence().mapNotNull { k ->
            val m = o.optJSONObject(k) ?: return@mapNotNull null
            k to ControlMode(m.optBoolean("turbo"), m.optBoolean("toggle"), m.optBoolean("aim"), m.optBoolean("hidden"))
        }.toMap()
    }.getOrDefault(emptyMap())

    fun decode(text: String?): Map<String, ControlEdit> = runCatching {
        val o = JSONObject(text ?: return emptyMap())
        o.keys().asSequence().mapNotNull { k ->
            val e = o.optJSONObject(k) ?: return@mapNotNull null
            k to ControlEdit(e.optDouble("dx", 0.0).toFloat(), e.optDouble("dy", 0.0).toFloat(), e.optDouble("s", 1.0).toFloat())
        }.toMap()
    }.getOrDefault(emptyMap())
}
