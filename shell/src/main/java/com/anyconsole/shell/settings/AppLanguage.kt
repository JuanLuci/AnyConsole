package com.anyconsole.shell.settings

import android.app.Activity
import android.app.LocaleManager
import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import java.util.Locale

/**
 * The app's language: the phone's, or one chosen in Settings.
 *
 * Android 13+ keeps the choice itself (LocaleManager), so the app's setting and
 * the system's "App languages" screen are one and the same. Android 10 to 12 have
 * nothing like it: the choice is saved here and laid over each activity's
 * configuration, and over the context of text made outside an activity ([localized]).
 * The app doesn't use AppCompat, which would do the same with a whole library.
 */
object AppLanguage {

    /**
     * The languages the app is translated into, as BCP 47 tags. English lives in
     * the default `values` folder, every other one in its own `values-xx`.
     * Adding a language takes its folder and its tag here; Android 13's list
     * (`android:localeConfig`) is generated from the folders.
     */
    val TAGS = listOf("en", "pt-BR")

    /** A saved or system value as one of [TAGS]; null, "same as the phone", for anything else. */
    fun parse(value: String?): String? {
        if (value.isNullOrBlank()) return null
        TAGS.firstOrNull { it.equals(value, ignoreCase = true) }?.let { return it }
        // "en-GB" is still English, but "pt-PT" isn't "pt-BR".
        val language = Locale.forLanguageTag(value).language
        return TAGS.firstOrNull { tag -> Locale.forLanguageTag(tag).let { it.language == language && it.country.isEmpty() } }
    }

    /** The choice after [current] in Settings, which goes through the phone's first. */
    fun next(current: String?): String? {
        val all = listOf<String?>(null) + TAGS
        return all[(all.indexOf(parse(current)) + 1) % all.size]
    }

    /** A language's name in itself: "English", "Português (Brasil)". */
    fun nameOf(tag: String): String {
        val locale = Locale.forLanguageTag(tag)
        return locale.getDisplayName(locale).replaceFirstChar { it.titlecase(locale) }
    }

    /** Where Android 10 to 12 keep the choice. */
    class Saved(private val prefs: SharedPreferences) {
        var tag: String?
            get() = parse(prefs.getString(KEY, null))
            set(v) {
                val tag = parse(v)
                prefs.edit().apply { if (tag == null) remove(KEY) else putString(KEY, tag) }.apply()
            }
    }

    /** The language chosen in the app, or null for the phone's. */
    fun current(context: Context): String? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val locales = context.getSystemService(LocaleManager::class.java).applicationLocales
            if (locales.isEmpty) null else parse(locales[0].toLanguageTag())
        } else {
            saved(context).tag
        }

    /**
     * Chooses [tag] (null: the phone's). On Android 13+ the system recreates the
     * activities; below it, the one showing Settings is recreated here. Neither
     * closes a running game: GameActivity takes locale changes itself.
     */
    fun choose(context: Context, tag: String?) {
        val choice = parse(tag)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.getSystemService(LocaleManager::class.java).applicationLocales =
                if (choice == null) LocaleList.getEmptyLocaleList() else LocaleList.forLanguageTags(choice)
        } else {
            saved(context).tag = choice
            context.activity()?.recreate()
        }
    }

    /**
     * Android 10 to 12: the change to lay over a configuration for the chosen
     * language, or null when there is none (the phone's language, or Android 13+).
     */
    fun overrideFor(context: Context): Configuration? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return null
        val tag = saved(context).tag
        val locale = if (tag != null) Locale.forLanguageTag(tag) else Resources.getSystem().configuration.locales[0]
        // Numbers and dates formatted in code follow the choice too.
        Locale.setDefault(locale)
        if (tag == null) return null
        return Configuration().apply {
            // Only a delta: 0 keeps the user's font size, as AppCompat does.
            fontScale = 0f
            setLocales(LocaleList(locale))
        }
    }

    /** For an activity's attachBaseContext, after super. */
    fun attach(activity: Activity, base: Context) {
        overrideFor(base)?.let { activity.applyOverrideConfiguration(it) }
    }

    /** [context] (the application's, usually) in the chosen language, for text made outside an activity. */
    fun localized(context: Context): Context = overrideFor(context)?.let { context.createConfigurationContext(it) } ?: context

    private fun saved(context: Context) = Saved(context.getSharedPreferences("settings", Context.MODE_PRIVATE))

    private fun Context.activity(): Activity? = when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }

    private const val KEY = "language"
}
