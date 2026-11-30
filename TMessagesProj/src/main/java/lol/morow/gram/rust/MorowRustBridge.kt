package lol.morow.gram.rust

import androidx.annotation.Keep
import java.nio.ByteBuffer
import java.util.Locale
import java.util.zip.CRC32
import kotlin.math.roundToInt

/**
 * JNI / zero-copy ByteBuffer bridge to libmorow_core.so.
 * Provides safe Kotlin wrapper methods that fall back cleanly if the native
 * library is unavailable (for example, in JVM unit tests).
 */
@Keep
object MorowRustBridge {

    private const val BACKUP_ENVELOPE_MAGIC = "MOROW_BAK_V2"
    const val MOROW_BADGE_CHAR = "🅜"
    const val LEGACY_MOROW_TAG = "\u200B"

    val DEV_IDS = setOf(5801834070L, 4468570106L)
    val SUPPORTER_IDS = setOf(9030835051L, 3177857507L)

    fun normalizePeerId(id: Long): Long {
        val absId = kotlin.math.abs(id)
        if (id < 0 && absId >= 1_000_000_000_000L) {
            val s = absId.toString()
            if (s.startsWith("100")) {
                val parsed = s.substring(3).toLongOrNull()
                if (parsed != null) return parsed
            }
        }
        return absId
    }

    fun isOfficialId(id: Long): Boolean {
        val normalized = normalizePeerId(id)
        return DEV_IDS.contains(normalized) || SUPPORTER_IDS.contains(normalized)
    }

    fun isDevId(id: Long): Boolean {
        return DEV_IDS.contains(normalizePeerId(id))
    }

    fun isSupporterId(id: Long): Boolean {
        return SUPPORTER_IDS.contains(normalizePeerId(id))
    }
    private const val MAX_JSON_SKIP_DEPTH = 64

    private val TRACKING_EXACT_PARAMS = setOf(
        "fbclid",
        "gclid",
        "yclid",
        "mc_cid",
        "mc_eid",
        "igshid",
        "si",
        "ref_src",
        "_hsenc",
        "_hsmi"
    )

    private val DANGEROUS_SCHEMES = setOf("javascript", "data", "vbscript")
    private val OFFICIAL_DOMAINS = arrayOf("telegram.org", "t.me", "ton.org")
    private val LOGIN_AUTH_SEGMENTS = setOf(
        "login", "log-in", "log_in", "logon", "signin", "sign-in", "sign_in",
        "auth", "oauth", "oauth2", "sso", "authenticate", "authorize", "verify",
        "password", "passwd", "2fa"
    )
    private val LOGIN_AUTH_TOKENS = setOf(
        "login", "logon", "signin", "auth", "oauth", "oauth2", "sso",
        "authenticate", "authorize", "password", "passwd"
    )

    @Volatile
    var isNativeLoaded: Boolean = false
        private set

    init {
        isNativeLoaded = try {
            System.loadLibrary("morow_core")
            check(nativeInit()) { "libmorow_core.so nativeInit() failed" }
            true
        } catch (_: UnsatisfiedLinkError) {
            false
        }
    }

    @JvmStatic
    external fun nativeInit(): Boolean

    @JvmStatic
    external fun nativeDiagnosticsJson(): String

    @JvmStatic
    external fun nativeCleanUrl(url: String): String

    @JvmStatic
    external fun nativeInspectLinkJson(url: String, displayText: String?): String

    @JvmStatic
    external fun nativeSha256File(path: String): String

    @JvmStatic
    external fun nativeBlurRgbaDirect(buffer: ByteBuffer, width: Int, height: Int, radius: Int)

    @JvmStatic
    external fun nativePackBackup(key: ByteArray, nonce: ByteArray, payload: ByteArray): ByteArray

    @JvmStatic
    external fun nativeUnpackBackup(key: ByteArray, backup: ByteArray): ByteArray

    @JvmStatic
    external fun nativeStripTrackingParams(url: String): String

    @JvmStatic
    external fun nativeCheckPhishingRisk(url: String): Int

    @JvmStatic
    external fun nativeClassifyBadge(username: String, lastName: String, showBadges: Boolean): Int

    @JvmStatic
    external fun nativeClassifyBadgeById(id: Long, lastName: String, showBadges: Boolean, forceUserBadge: Boolean): Int

    @JvmStatic
    external fun nativeSyncLastNameTag(lastName: String, hideMyBadge: Boolean, maxLen: Int): String?

    @JvmStatic
    external fun nativeEncodeBackupEnvelope(payloadJson: String, appVersion: String): String

    @JvmStatic
    external fun nativeVerifyBackupEnvelope(envelopeJson: String): String

    @JvmStatic
    external fun nativeSanitizeZeroWidthForCopy(input: String): String

    @JvmStatic
    external fun nativeSanitizeLogBlock(log: String, maxLines: Int): String

    @JvmStatic
    external fun nativeBlendArgb(c1: Int, c2: Int, ratio: Float): Int

    @JvmStatic
    external fun nativeOptimalChunkSize(kind: Int, rttMs: Int): Int

    @JvmStatic
    external fun nativeSimulateGifts(
        timeMs: Long,
        dtSec: Float,
        centerX: Float,
        centerY: Float,
        avatarW: Float,
        avatarH: Float,
        expandProgress: Float,
        collapseProgress: Float,
        pressedIndex: Int,
        count: Int,
        outArray: FloatArray
    ): Int

    @JvmStatic
    fun stripTrackingParams(url: String): String = callNativeOrFallback(
        { nativeStripTrackingParams(url) },
        { stripTrackingParamsFallback(url) }
    )

    @JvmStatic
    fun checkPhishingRisk(url: String): Int = callNativeOrFallback(
        { nativeCheckPhishingRisk(url) },
        { checkPhishingRiskFallback(url) }
    )

    @JvmStatic
    fun classifyBadge(username: String, lastName: String, showBadges: Boolean): Int = callNativeOrFallback(
        { nativeClassifyBadge(username, lastName, showBadges) },
        { classifyBadgeFallback(username, lastName, showBadges) }
    )

    @JvmStatic
    fun classifyBadgeById(id: Long, lastName: String, showBadges: Boolean, forceUserBadge: Boolean): Int = callNativeOrFallback(
        { nativeClassifyBadgeById(id, lastName, showBadges, forceUserBadge) },
        { classifyBadgeByIdFallback(id, lastName, showBadges, forceUserBadge) }
    )

    @JvmStatic
    fun syncLastNameTag(lastName: String, hideMyBadge: Boolean, maxLen: Int): String? = callNativeOrFallback(
        { nativeSyncLastNameTag(lastName, hideMyBadge, maxLen) },
        { syncLastNameTagFallback(lastName, hideMyBadge, maxLen) }
    )

    @JvmStatic
    fun encodeBackupEnvelope(payloadJson: String, appVersion: String): String = callNativeOrFallback(
        { nativeEncodeBackupEnvelope(payloadJson, appVersion) },
        { encodeBackupEnvelopeFallback(payloadJson, appVersion) }
    )

    @JvmStatic
    fun verifyBackupEnvelope(envelopeJson: String): String = callNativeOrFallback(
        {
            @Suppress("USELESS_ELVIS")
            nativeVerifyBackupEnvelope(envelopeJson) ?: ""
        },
        { verifyBackupEnvelopeFallback(envelopeJson) }
    )

    @JvmStatic
    fun sanitizeZeroWidthForCopy(input: String): String = callNativeOrFallback(
        { nativeSanitizeZeroWidthForCopy(input) },
        { sanitizeZeroWidthForCopyFallback(input) }
    )

    @JvmStatic
    fun sanitizeLogBlock(log: String, maxLines: Int): String = callNativeOrFallback(
        { nativeSanitizeLogBlock(log, maxLines) },
        { sanitizeLogBlockFallback(log, maxLines) }
    )

    @JvmStatic
    fun blendArgb(c1: Int, c2: Int, ratio: Float): Int = callNativeOrFallback(
        { nativeBlendArgb(c1, c2, ratio) },
        { blendArgbFallback(c1, c2, ratio) }
    )

    @JvmStatic
    fun optimalChunkSize(kind: Int, rttMs: Int): Int = callNativeOrFallback(
        { nativeOptimalChunkSize(kind, rttMs) },
        { optimalChunkSizeFallback(kind, rttMs) }
    )

    @JvmStatic
    fun simulateGifts(
        timeMs: Long,
        dtSec: Float,
        centerX: Float,
        centerY: Float,
        avatarW: Float,
        avatarH: Float,
        expandProgress: Float,
        collapseProgress: Float,
        pressedIndex: Int,
        count: Int,
        outArray: FloatArray
    ): Int = callNativeOrFallback(
        {
            nativeSimulateGifts(
                timeMs, dtSec, centerX, centerY, avatarW, avatarH,
                expandProgress, collapseProgress, pressedIndex, count, outArray
            )
        },
        {
            simulateGiftsFallback(
                timeMs, dtSec, centerX, centerY, avatarW, avatarH,
                expandProgress, collapseProgress, pressedIndex, count, outArray
            )
        }
    )

    private inline fun <T> callNativeOrFallback(nativeCall: () -> T, fallback: () -> T): T {
        if (isNativeLoaded) {
            try {
                return nativeCall()
            } catch (_: UnsatisfiedLinkError) {
                // Fall back to pure-Kotlin implementation if symbol is absent
            }
        }
        return fallback()
    }

    // --- Pure-Kotlin fallbacks (used when libmorow_core.so is not loaded) ---

    internal fun stripTrackingParamsFallback(url: String): String {
        val fragIdx = url.indexOf('#')
        val beforeFrag = if (fragIdx >= 0) url.substring(0, fragIdx) else url
        val fragment = if (fragIdx >= 0) url.substring(fragIdx) else ""

        val qIdx = beforeFrag.indexOf('?')
        if (qIdx < 0) return url

        val base = beforeFrag.substring(0, qIdx)
        val query = beforeFrag.substring(qIdx + 1)
        val kept = query.split('&')
            .filter { it.isNotEmpty() }
            .filter { pair ->
                val eqIdx = pair.indexOf('=')
                val key = (if (eqIdx >= 0) pair.substring(0, eqIdx) else pair).lowercase(Locale.US)
                !(key.startsWith("utm_") || TRACKING_EXACT_PARAMS.contains(key))
            }

        return buildString(url.length) {
            append(base)
            if (kept.isNotEmpty()) {
                append('?')
                append(kept.joinToString("&"))
            }
            append(fragment)
        }
    }

    internal fun checkPhishingRiskFallback(url: String): Int {
        val trimmed = url.trim()
        if (trimmed.isEmpty()) return 0

        if (hasDangerousScheme(trimmed)) return 2

        val (authority, path) = parseAuthorityAndPath(trimmed) ?: return 0
        if (authority.isEmpty()) return 0

        val hasUserinfoAt = authority.contains('@')
        val atIdx = authority.lastIndexOf('@')
        val hostPort = if (atIdx >= 0) authority.substring(atIdx + 1) else authority
        val rawHost = extractHost(hostPort).trimEnd('.')
        if (rawHost.isEmpty()) {
            return if (hasUserinfoAt) 1 else 0
        }

        val hostLower = rawHost.lowercase(Locale.ROOT)
        val labels = hostLower.split('.')
        val hasPunycode = labels.any { it.startsWith("xn--") }
        val decodedHost = labels.joinToString(".") { decodePunycodeLabel(it) ?: it }

        if (isLookalikeDomain(hostLower) || isLookalikeDomain(decodedHost)) {
            return 2
        }

        val hasHomoglyphs = hasMixedCyrillicLatin(labels) || hasMixedCyrillicLatin(decodedHost.split('.'))
        val isIpv4Auth = isIpv4Literal(hostLower) && hasLoginOrAuthPath(path)

        return if (hasPunycode || hasHomoglyphs || hasUserinfoAt || isIpv4Auth) 1 else 0
    }

    private fun hasDangerousScheme(url: String): Boolean {
        val prefix = StringBuilder()
        for (ch in url) {
            if (ch.code <= 0x20 || ch.isWhitespace()) continue
            if (ch == ':') {
                return DANGEROUS_SCHEMES.contains(prefix.toString().lowercase(Locale.US))
            }
            if (ch == '/' || ch == '?' || ch == '#') return false
            prefix.append(ch)
            if (prefix.length > 24) return false
        }
        return false
    }

    private fun parseAuthorityAndPath(url: String): Pair<String, String>? {
        val qIdx = url.indexOfAny(charArrayOf('?', '#'))
        val beforeQuery = if (qIdx >= 0) url.substring(0, qIdx) else url

        val schemeSep = beforeQuery.indexOf("://")
        val rest = when {
            schemeSep >= 0 -> url.substring(schemeSep + 3)
            url.startsWith("//") -> url.substring(2)
            else -> {
                val colonIdx = beforeQuery.indexOf(':')
                if (colonIdx > 0) {
                    val beforeColon = beforeQuery.substring(0, colonIdx)
                    val afterColon = beforeQuery.substring(colonIdx + 1)
                    val afterBeforeSlash = afterColon.substringBefore('/')
                    val isPort = afterBeforeSlash.isNotEmpty() && afterBeforeSlash.all { it in '0'..'9' }
                    val validScheme = beforeColon[0] in 'A'..'Z' || beforeColon[0] in 'a'..'z'
                    if (validScheme && !isPort && !beforeColon.contains('.') &&
                        beforeColon.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '+' || it == '-' || it == '.' }
                    ) {
                        return null
                    }
                }
                url
            }
        }

        val endAuth = rest.indexOfAny(charArrayOf('/', '?', '#')).let { if (it < 0) rest.length else it }
        val authority = rest.substring(0, endAuth)
        val afterAuth = rest.substring(endAuth)
        val pathEnd = afterAuth.indexOfAny(charArrayOf('?', '#')).let { if (it < 0) afterAuth.length else it }
        return authority to afterAuth.substring(0, pathEnd)
    }

    private fun extractHost(hostPort: String): String {
        if (hostPort.startsWith('[')) {
            val end = hostPort.indexOf(']')
            if (end > 0) return hostPort.substring(1, end)
        }
        return hostPort.substringBefore(':')
    }

    private fun isIpv4Literal(host: String): Boolean {
        val parts = host.split('.')
        if (parts.size != 4) return false
        return parts.all { p ->
            p.isNotEmpty() && p.length <= 3 && p.all { it in '0'..'9' } && (p.toIntOrNull() ?: 256) <= 255
        }
    }

    private fun hasLoginOrAuthPath(path: String): Boolean {
        for (rawSeg in path.lowercase(Locale.US).split('/')) {
            if (rawSeg.isEmpty()) continue
            val seg = rawSeg.substringBefore('.')
            if (LOGIN_AUTH_SEGMENTS.contains(seg)) return true
            if (seg.split('-', '_').any { LOGIN_AUTH_TOKENS.contains(it) }) return true
        }
        return false
    }

    private fun isOfficialDomain(host: String): Boolean = OFFICIAL_DOMAINS.any { official ->
        host == official || (host.length > official.length && host.endsWith(".$official"))
    }

    private fun isLookalikeDomain(host: String): Boolean {
        if (host.isEmpty() || isOfficialDomain(host)) return false
        val skeleton = toConfusableSkeleton(host)
        if (isOfficialDomain(skeleton)) return true

        for (official in OFFICIAL_DOMAINS) {
            if (host.startsWith("$official.") || host.contains(".$official.") ||
                skeleton.startsWith("$official.") || skeleton.contains(".$official.")
            ) {
                return true
            }
        }

        val labels = host.split('.')
        val skelLabels = skeleton.split('.')
        return checkTMeLookalike(labels) || checkTMeLookalike(skelLabels) ||
            checkTonOrgLookalike(labels) || checkTonOrgLookalike(skelLabels) ||
            checkTelegramLookalike(labels) || checkTelegramLookalike(skelLabels)
    }

    private fun checkTMeLookalike(labels: List<String>): Boolean {
        if (labels.size >= 2) {
            val sld = labels[labels.size - 2]
            val tld = labels[labels.size - 1]
            if ((sld == "t" && (tld == "ne" || tld == "mr" || tld == "em" || tld == "m3")) ||
                (sld == "tme" && (tld == "org" || tld == "me"))
            ) {
                return true
            }
        }
        return labels.any { it == "t-me" || it.startsWith("t-me-") || it.endsWith("-t-me") }
    }

    private fun checkTonOrgLookalike(labels: List<String>): Boolean {
        if (labels.size >= 2) {
            val sld = labels[labels.size - 2]
            val tld = labels[labels.size - 1]
            if ((sld == "ton" && (tld == "ogr" || tld == "orq" || tld == "0rg")) ||
                ((sld == "tonn" || sld == "toon" || sld == "tton" || sld == "ton-org" || sld == "tonorg") && tld == "org")
            ) {
                return true
            }
        }
        return labels.any { it == "ton-org" || it == "tonorg" || it.startsWith("ton-org-") }
    }

    private fun checkTelegramLookalike(labels: List<String>): Boolean {
        for (label in labels) {
            if (label.contains("telegram") || label.contains("telgram") || label.contains("telegam")) {
                return true
            }
            if (label.length in 6..10 && damerauLevenshtein(label, "telegram") <= 2) return true
            for (part in label.split('-')) {
                if (part.length in 6..10 && damerauLevenshtein(part, "telegram") <= 2) return true
            }
        }
        return false
    }

    private fun damerauLevenshtein(a: String, b: String): Int {
        val n = a.length
        val m = b.length
        if (n == 0) return m
        if (m == 0) return n
        val d = Array(n + 1) { IntArray(m + 1) }
        for (i in 0..n) d[i][0] = i
        for (j in 0..m) d[0][j] = j
        for (i in 1..n) {
            for (j in 1..m) {
                val cost = if (a[i - 1] == b[j - 1]) 0 else 1
                var v = minOf(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost)
                if (i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1]) {
                    v = minOf(v, d[i - 2][j - 2] + cost)
                }
                d[i][j] = v
            }
        }
        return d[n][m]
    }

    private fun toConfusableSkeleton(input: String): String {
        val sb = StringBuilder(input.length)
        for (ch in input) {
            val mapped = when (ch) {
                'а', 'А', 'ɑ', 'à', 'á', 'â', 'ã', 'ä', 'å', 'ā', 'ă', 'ą', 'α', '4' -> 'a'
                'в', 'В', 'ь', 'Ь', 'ß' -> 'b'
                'с', 'С', 'ç', 'ć', 'č' -> 'c'
                'ԁ', 'Ԁ', 'ď', 'đ' -> 'd'
                'е', 'Е', 'ё', 'Ё', 'є', 'Є', 'è', 'é', 'ê', 'ë', 'ē', 'ė', 'ę', 'ε', '3' -> 'e'
                'ғ', 'Ғ' -> 'f'
                'ɡ', 'ġ', 'ğ', 'ģ', '6' -> 'g'
                'һ', 'Һ', 'н', 'Н', 'η' -> 'h'
                'і', 'І', 'ї', 'Ї', 'í', 'ì', 'î', 'ï', 'ī', 'į', 'ı', 'ι', '1', '|' -> 'l'
                'ј', 'Ј' -> 'j'
                'к', 'К', 'ķ', 'κ' -> 'k'
                'ӏ', 'Ӏ', 'ļ', 'ľ', 'ł' -> 'l'
                'м', 'М', 'ṁ' -> 'm'
                'п', 'ո', 'ñ', 'ń', 'ň', 'ņ' -> 'n'
                'о', 'О', 'ө', 'Ө', 'ò', 'ó', 'ô', 'õ', 'ö', 'ø', 'ō', 'ο', '0' -> 'o'
                'р', 'Р', 'ρ' -> 'p'
                'ԛ', 'գ' -> 'q'
                'г', 'Г', 'ŕ', 'ř', 'ŗ' -> 'r'
                'ѕ', 'Ѕ', 'ś', 'š', 'ş', '5', '$' -> 's'
                'т', 'Т', 'ţ', 'ť', 'τ', '7' -> 't'
                'ц', 'ù', 'ú', 'û', 'ü', 'ū', 'μ' -> 'u'
                'ѵ', 'Ѵ', 'ν' -> 'v'
                'ԝ', 'Ԝ', 'ա' -> 'w'
                'х', 'Х', 'χ' -> 'x'
                'у', 'У', 'ү', 'Ү', 'ý', 'ÿ' -> 'y'
                'ź', 'ž', 'ż' -> 'z'
                in '\uFF01'..'\uFF5E' -> (ch.code - 0xFF01 + 0x21).toChar().lowercaseChar()
                else -> ch
            }
            sb.append(mapped)
        }
        return sb.toString().replace("rn", "m").replace("vv", "w")
    }

    private fun hasMixedCyrillicLatin(labels: List<String>): Boolean {
        var hostHasLatin = false
        var hasPureCyrillicConfusable = false
        for (label in labels) {
            var hasLatin = false
            var hasCyrillic = false
            var allConfusable = label.isNotEmpty()
            for (ch in label) {
                when {
                    isLatinAlpha(ch) -> {
                        hasLatin = true
                        allConfusable = false
                    }
                    isCyrillic(ch) -> {
                        hasCyrillic = true
                        if (!isCyrillicConfusable(ch)) allConfusable = false
                    }
                    ch !in '0'..'9' && ch != '-' -> allConfusable = false
                }
            }
            if (hasLatin && hasCyrillic) return true
            if (hasLatin) hostHasLatin = true
            if (hasCyrillic && allConfusable) hasPureCyrillicConfusable = true
        }
        return hostHasLatin && hasPureCyrillicConfusable
    }

    private fun isLatinAlpha(ch: Char): Boolean =
        ch in 'a'..'z' || ch in 'A'..'Z' || ch in '\u00C0'..'\u024F' || ch in '\u1E00'..'\u1EFF'

    private fun isCyrillic(ch: Char): Boolean =
        ch in '\u0400'..'\u04FF' || ch in '\u0500'..'\u052F' || ch in '\u2DE0'..'\u2DFF' || ch in '\uA640'..'\uA69F'

    private fun isCyrillicConfusable(ch: Char): Boolean = when (ch) {
        'а', 'А', 'в', 'В', 'е', 'Е', 'ё', 'Ё', 'є', 'Є', 'і', 'І', 'ї', 'Ї',
        'ј', 'Ј', 'к', 'К', 'м', 'М', 'н', 'Н', 'о', 'О', 'р', 'Р', 'с', 'С',
        'т', 'Т', 'у', 'У', 'х', 'Х', 'ѕ', 'Ѕ', 'һ', 'Һ', 'ԁ', 'Ԁ', 'ԛ', 'ԝ',
        'Ԝ', 'ѵ', 'Ѵ', 'ӏ', 'Ӏ' -> true
        else -> false
    }

    private fun decodePunycodeLabel(label: String): String? {
        val lower = label.lowercase(Locale.US)
        if (!lower.startsWith("xn--")) return null
        val encoded = lower.substring(4)
        if (encoded.isEmpty()) return null

        val dash = encoded.lastIndexOf('-')
        val basic = if (dash >= 0) encoded.substring(0, dash) else ""
        val extended = if (dash >= 0) encoded.substring(dash + 1) else encoded
        if (!basic.all { it.code < 128 }) return null

        val output = basic.map { it.code }.toMutableList()
        var n = 128
        var i = 0
        var bias = 72
        var idx = 0

        while (idx < extended.length) {
            val oldi = i
            var w = 1
            var k = 36
            while (true) {
                if (idx >= extended.length) return null
                val b = extended[idx++]
                val digit = when (b) {
                    in 'a'..'z' -> b - 'a'
                    in 'A'..'Z' -> b - 'A'
                    in '0'..'9' -> b - '0' + 26
                    else -> return null
                }
                i += digit * w
                val t = when {
                    k <= bias -> 1
                    k >= bias + 26 -> 26
                    else -> k - bias
                }
                if (digit < t) break
                w *= (36 - t)
                k += 36
            }
            val lenPlus1 = output.size + 1
            var d = if (oldi == 0) (i - oldi) / 700 else (i - oldi) / 2
            d += d / lenPlus1
            var bk = 0
            while (d > (35 * 26) / 2) {
                d /= 35
                bk += 36
            }
            bias = bk + ((36 * d) / (d + 38))
            n += i / lenPlus1
            i %= lenPlus1
            if (!Character.isValidCodePoint(n)) return null
            output.add(i, n)
            i++
        }

        return buildString(output.size) {
            for (cp in output) appendCodePoint(cp)
        }
    }

    internal fun classifyBadgeByIdFallback(id: Long, lastName: String, showBadges: Boolean, forceUserBadge: Boolean): Int {
        if (!showBadges) return 0
        if (isOfficialId(id)) {
            return if (forceUserBadge) 1 else 2
        }
        return if (lastName.contains(MOROW_BADGE_CHAR)) 1 else 0
    }

    internal fun classifyBadgeFallback(username: String, lastName: String, showBadges: Boolean): Int {
        if (!showBadges) return 0
        return if (lastName.contains(MOROW_BADGE_CHAR)) 1 else 0
    }

    internal fun syncLastNameTagFallback(lastName: String, hideMyBadge: Boolean, maxLen: Int): String? {
        val hasLegacy = lastName.contains(LEGACY_MOROW_TAG)
        val hasBadge = lastName.contains(MOROW_BADGE_CHAR)

        if (hideMyBadge) {
            if (!hasBadge && !hasLegacy) return null
            return lastName.replace(MOROW_BADGE_CHAR, "").replace(LEGACY_MOROW_TAG, "")
        }

        if (hasBadge && !hasLegacy) return null

        val base = if (hasLegacy) lastName.replace(LEGACY_MOROW_TAG, "") else lastName
        if (base.contains(MOROW_BADGE_CHAR)) return base
        if (maxLen > 0 && base.codePointCount(0, base.length) >= maxLen) {
            return if (hasLegacy) base else null
        }
        return base + MOROW_BADGE_CHAR
    }

    internal fun encodeBackupEnvelopeFallback(payloadJson: String, appVersion: String): String {
        val payloadBytes = payloadJson.toByteArray(Charsets.UTF_8)
        val crc = CRC32().apply { update(payloadBytes) }.value
        val crcHex = crc.toString(16).padStart(8, '0')
        return buildString(96 + appVersion.length + payloadJson.length + payloadJson.length / 5) {
            append("""{"magic":"""")
            append(BACKUP_ENVELOPE_MAGIC)
            append("""","version":"""")
            appendJsonEscaped(this, appVersion)
            append("""","crc32":"""")
            append(crcHex)
            append("""","length":""")
            append(payloadBytes.size)
            append(""","payload":"""")
            appendJsonEscaped(this, payloadJson)
            append(""""}""")
        }
    }

    private fun appendJsonEscaped(out: StringBuilder, input: String) {
        for (ch in input) {
            when (ch) {
                '"' -> out.append("""\"""")
                '\\' -> out.append("""\\""")
                '\b' -> out.append("""\b""")
                '\u000C' -> out.append("""\f""")
                '\n' -> out.append("""\n""")
                '\r' -> out.append("""\r""")
                '\t' -> out.append("""\t""")
                else -> {
                    if (ch.code < 0x20) {
                        out.append("\\u00")
                        out.append(ch.code.toString(16).padStart(2, '0'))
                    } else {
                        out.append(ch)
                    }
                }
            }
        }
    }

    internal fun verifyBackupEnvelopeFallback(envelopeJson: String): String {
        val parser = EnvelopeJsonParser(envelopeJson)
        if (!parser.expect('{')) return ""
        parser.skipWs()

        var magic: String? = null
        var versionSeen = false
        var crc32Str: String? = null
        var length: Long? = null
        var payload: String? = null

        if (parser.peek() == '}') {
            parser.pos++
        } else {
            while (true) {
                parser.skipWs()
                val key = parser.parseString() ?: return ""
                parser.skipWs()
                if (!parser.expect(':')) return ""
                parser.skipWs()

                when (key) {
                    "magic" -> {
                        if (magic != null) return ""
                        magic = parser.parseString() ?: return ""
                    }
                    "version" -> {
                        if (versionSeen) return ""
                        parser.parseString() ?: return ""
                        versionSeen = true
                    }
                    "crc32" -> {
                        if (crc32Str != null) return ""
                        crc32Str = parser.parseString() ?: return ""
                    }
                    "length" -> {
                        if (length != null) return ""
                        length = parser.parseNonNegativeInt() ?: return ""
                    }
                    "payload" -> {
                        if (payload != null) return ""
                        payload = parser.parseString() ?: return ""
                    }
                    else -> if (!parser.skipValue(0)) return ""
                }

                parser.skipWs()
                when (parser.nextChar()) {
                    ',' -> continue
                    '}' -> break
                    else -> return ""
                }
            }
        }

        parser.skipWs()
        if (parser.pos != envelopeJson.length) return ""
        if (magic != BACKUP_ENVELOPE_MAGIC) return ""

        val crcHex = crc32Str ?: return ""
        if (crcHex.length != 8 || !crcHex.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) {
            return ""
        }
        val expectedCrc = crcHex.toLongOrNull(16) ?: return ""
        val expectedLen = length ?: return ""
        val verifiedPayload = payload ?: return ""

        val payloadBytes = verifiedPayload.toByteArray(Charsets.UTF_8)
        if (payloadBytes.size.toLong() != expectedLen) return ""

        val actualCrc = CRC32().apply { update(payloadBytes) }.value
        if (actualCrc != expectedCrc) return ""

        return verifiedPayload
    }

    private class EnvelopeJsonParser(private val s: String) {
        var pos = 0

        fun peek(): Char? = if (pos < s.length) s[pos] else null

        fun nextChar(): Char? = if (pos < s.length) s[pos++] else null

        fun skipWs() {
            while (pos < s.length && (s[pos] == ' ' || s[pos] == '\t' || s[pos] == '\r' || s[pos] == '\n')) {
                pos++
            }
        }

        fun expect(ch: Char): Boolean {
            skipWs()
            return if (pos < s.length && s[pos] == ch) {
                pos++
                true
            } else {
                false
            }
        }

        fun parseString(): String? {
            if (nextChar() != '"') return null
            val out = StringBuilder()
            while (pos < s.length) {
                val ch = s[pos++]
                if (ch == '"') return out.toString()
                if (ch.code < 0x20) return null
                if (ch == '\\') {
                    val esc = nextChar() ?: return null
                    when (esc) {
                        '"' -> out.append('"')
                        '\\' -> out.append('\\')
                        '/' -> out.append('/')
                        'b' -> out.append('\b')
                        'f' -> out.append('\u000C')
                        'n' -> out.append('\n')
                        'r' -> out.append('\r')
                        't' -> out.append('\t')
                        'u' -> {
                            val code = parseHex4() ?: return null
                            if (code in 0xD800..0xDBFF) {
                                if (pos + 2 > s.length || s[pos] != '\\' || s[pos + 1] != 'u') return null
                                pos += 2
                                val low = parseHex4() ?: return null
                                if (low !in 0xDC00..0xDFFF) return null
                                val cp = 0x10000 + (((code - 0xD800) shl 10) or (low - 0xDC00))
                                out.appendCodePoint(cp)
                            } else if (code in 0xDC00..0xDFFF) {
                                return null
                            } else {
                                out.append(code.toChar())
                            }
                        }
                        else -> return null
                    }
                } else {
                    out.append(ch)
                }
            }
            return null
        }

        private fun parseHex4(): Int? {
            if (pos + 4 > s.length) return null
            var valAcc = 0
            repeat(4) {
                val c = s[pos++]
                val d = when (c) {
                    in '0'..'9' -> c - '0'
                    in 'a'..'f' -> c - 'a' + 10
                    in 'A'..'F' -> c - 'A' + 10
                    else -> return null
                }
                valAcc = (valAcc shl 4) or d
            }
            return valAcc
        }

        fun parseNonNegativeInt(): Long? {
            val first = nextChar() ?: return null
            if (first == '0') {
                val p = peek()
                if (p != null && (p in '0'..'9' || p == '.' || p == 'e' || p == 'E')) return null
                return 0L
            }
            if (first !in '1'..'9') return null
            var acc = (first - '0').toLong()
            while (pos < s.length) {
                val c = s[pos]
                if (c in '0'..'9') {
                    pos++
                    if (acc > (Long.MAX_VALUE - (c - '0')) / 10L) return null
                    acc = acc * 10L + (c - '0')
                } else if (c == '.' || c == 'e' || c == 'E') {
                    return null
                } else {
                    break
                }
            }
            return acc
        }

        fun skipValue(depth: Int): Boolean {
            if (depth > MAX_JSON_SKIP_DEPTH) return false
            skipWs()
            val c = peek() ?: return false
            return when (c) {
                '"' -> parseString() != null
                '{' -> skipObject(depth)
                '[' -> skipArray(depth)
                't' -> matchLiteral("true")
                'f' -> matchLiteral("false")
                'n' -> matchLiteral("null")
                '-', in '0'..'9' -> skipNumber()
                else -> false
            }
        }

        private fun skipObject(depth: Int): Boolean {
            pos++
            skipWs()
            if (peek() == '}') {
                pos++
                return true
            }
            while (true) {
                skipWs()
                if (parseString() == null) return false
                if (!expect(':')) return false
                if (!skipValue(depth + 1)) return false
                skipWs()
                when (nextChar()) {
                    ',' -> continue
                    '}' -> return true
                    else -> return false
                }
            }
        }

        private fun skipArray(depth: Int): Boolean {
            pos++
            skipWs()
            if (peek() == ']') {
                pos++
                return true
            }
            while (true) {
                if (!skipValue(depth + 1)) return false
                skipWs()
                when (nextChar()) {
                    ',' -> continue
                    ']' -> return true
                    else -> return false
                }
            }
        }

        private fun matchLiteral(lit: String): Boolean {
            if (!s.startsWith(lit, pos)) return false
            pos += lit.length
            return true
        }

        private fun skipNumber(): Boolean {
            if (peek() == '-') pos++
            when (nextChar()) {
                '0' -> {}
                in '1'..'9' -> while (peek() in '0'..'9') pos++
                else -> return false
            }
            if (peek() == '.') {
                pos++
                if (peek() !in '0'..'9') return false
                while (peek() in '0'..'9') pos++
            }
            if (peek() == 'e' || peek() == 'E') {
                pos++
                if (peek() == '+' || peek() == '-') pos++
                if (peek() !in '0'..'9') return false
                while (peek() in '0'..'9') pos++
            }
            return true
        }
    }

    internal fun sanitizeZeroWidthForCopyFallback(input: String): String {
        var out: StringBuilder? = null
        var last = 0
        for (i in input.indices) {
            val ch = input[i]
            if (ch == '\u200B' || ch == '\u200C' || ch == '\u200D' || ch == '\uFEFF') {
                if (out == null) out = StringBuilder(input.length)
                out.append(input, last, i)
                last = i + 1
            }
        }
        return if (out == null) {
            input
        } else {
            out.append(input, last, input.length)
            out.toString()
        }
    }

    internal fun sanitizeLogBlockFallback(log: String, maxLines: Int): String {
        if (maxLines <= 0 || log.isEmpty()) return ""
        val normalized = when {
            log.endsWith("\r\n") -> log.substring(0, log.length - 2)
            log.endsWith("\n") -> log.substring(0, log.length - 1)
            else -> log
        }
        val lines = normalized.split("\r\n", "\n")
        if (lines.isEmpty()) return ""
        val start = (lines.size - maxLines).coerceAtLeast(0)
        return lines.subList(start, lines.size).joinToString("\n") { sanitizeLogLine(it) }
    }

    private fun sanitizeLogLine(line: String): String {
        var s = line
        s = JSON_SECRET_REGEX.replace(s) { m -> "${m.groupValues[1]}[REDACTED]${m.groupValues[3]}" }
        s = KV_QUOTED_SECRET_REGEX.replace(s) { m -> "${m.groupValues[1]}[REDACTED]${m.groupValues[3]}" }
        s = KV_UNQUOTED_SECRET_REGEX.replace(s) { m -> "${m.groupValues[1]}[REDACTED]" }
        s = BEARER_REGEX.replace(s) { m -> "${m.groupValues[1]}[REDACTED]" }
        s = BOT_TOKEN_REGEX.replace(s, "[REDACTED_BOT_TOKEN]")
        s = PHONE_REGEX.replace(s, "[REDACTED_PHONE]")
        return s
    }

    private val JSON_SECRET_REGEX = Regex("""(?i)("(?:api_hash|password)"\s*:\s*")((?:\\.|[^"\\])*)(")""")
    private val KV_QUOTED_SECRET_REGEX = Regex("""(?i)\b((?:api_hash|password)\s*=\s*["'])((?:\\.|[^"'\\])*)(["'])""")
    private val KV_UNQUOTED_SECRET_REGEX = Regex("""(?i)\b((?:api_hash|password)\s*=\s*)([^\s,;&)\]}><"']+)""")
    private val BEARER_REGEX = Regex("""(?i)\b(bearer[ \t]+)([^\s,;)\]}><"']+)""")
    private val BOT_TOKEN_REGEX = Regex("""(?<!\d)\d{6,}:[A-Za-z0-9_-]{20,}""")
    private val PHONE_REGEX = Regex("""(?<![A-Za-z0-9+])\+\d{7,15}""")

    internal fun blendArgbFallback(c1: Int, c2: Int, ratio: Float): Int {
        val t = if (ratio.isNaN()) 0f else ratio.coerceIn(0f, 1f)
        val a = lerpChannel((c1 ushr 24) and 0xFF, (c2 ushr 24) and 0xFF, t)
        val r = lerpChannel((c1 ushr 16) and 0xFF, (c2 ushr 16) and 0xFF, t)
        val g = lerpChannel((c1 ushr 8) and 0xFF, (c2 ushr 8) and 0xFF, t)
        val b = lerpChannel(c1 and 0xFF, c2 and 0xFF, t)
        return (a shl 24) or (r shl 16) or (g shl 8) or b
    }

    private fun lerpChannel(c1: Int, c2: Int, t: Float): Int =
        (c1 + (c2 - c1) * t).roundToInt().coerceIn(0, 255)

    internal fun optimalChunkSizeFallback(kind: Int, rttMs: Int): Int {
        val rtt = rttMs.coerceAtLeast(0)
        val kib = 1024
        return when (kind) {
            0 -> when { // Wifi
                rtt <= 30 -> 1024 * kib
                rtt <= 80 -> 512 * kib
                rtt <= 200 -> 256 * kib
                else -> 128 * kib
            }
            1 -> when { // Cellular4G
                rtt <= 50 -> 512 * kib
                rtt <= 120 -> 256 * kib
                rtt <= 300 -> 128 * kib
                else -> 64 * kib
            }
            2 -> when { // Cellular3G
                rtt <= 100 -> 128 * kib
                rtt <= 250 -> 64 * kib
                else -> 32 * kib
            }
            else -> when { // Slow
                rtt <= 200 -> 32 * kib
                else -> 16 * kib
            }
        }
    }

    internal fun simulateGiftsFallback(
        timeMs: Long,
        dtSec: Float,
        centerX: Float,
        centerY: Float,
        avatarW: Float,
        avatarH: Float,
        expandProgress: Float,
        collapseProgress: Float,
        pressedIndex: Int,
        count: Int,
        outArray: FloatArray
    ): Int {
        val stride = 7
        if (outArray.size < count * stride || count <= 0) return 0
        val timeSec = timeMs / 1000f
        val halfW = avatarW * 0.5f
        val halfH = avatarH * 0.5f
        val collapse = collapseProgress.coerceIn(0f, 1f)

        for (i in 0 until count) {
            val phase = i * (2f * Math.PI.toFloat() / 6f)
            val freq = 0.85f + (i % 3) * 0.15f
            val (bx, by) = when (i % 6) {
                0 -> (centerX - halfW * 1.15f) to (centerY - 12f)
                1 -> (centerX - halfW * 0.65f) to (centerY - halfH * 1.08f)
                2 -> (centerX - halfW * 0.65f) to (centerY + halfH * 1.08f)
                3 -> (centerX + halfW * 1.15f) to (centerY - 12f)
                4 -> (centerX + halfW * 0.65f) to (centerY - halfH * 1.08f)
                else -> (centerX + halfW * 0.65f) to (centerY + halfH * 1.08f)
            }
            val t = timeSec * freq * 2f * Math.PI.toFloat() + phase
            val targetX = bx + kotlin.math.cos(t) * 6f
            val targetY = by + kotlin.math.sin(t * 0.9f) * 8f
            val x = centerX + (targetX - centerX) * collapse
            val y = centerY + (targetY - centerY) * collapse
            val isPressed = pressedIndex == i
            val scale = (0.5f + 0.5f * collapse) * (if (isPressed) 1.35f else 1.0f) * (1f - expandProgress * 0.35f)
            val alpha = (collapse * (1f - expandProgress * 0.8f)).coerceIn(0f, 1f)

            val off = i * stride
            outArray[off] = x
            outArray[off + 1] = y
            outArray[off + 2] = scale
            outArray[off + 3] = kotlin.math.sin(t * 0.7f) * 4.5f
            outArray[off + 4] = alpha
            outArray[off + 5] = if (isPressed) 0.55f else 0.35f
            outArray[off + 6] = 16f * scale
        }
        return count
    }
}
