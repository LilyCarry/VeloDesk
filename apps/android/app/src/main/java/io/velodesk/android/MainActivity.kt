package io.velodesk.android

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.webkit.WebViewAssetLoader
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

class MainActivity : AppCompatActivity() {

    private lateinit var webView: WebView
    private lateinit var assetLoader: WebViewAssetLoader
    private var immersiveEnabled: Boolean = false
    private var wasPaused: Boolean = false
    private val updateExecutor: ExecutorService = Executors.newSingleThreadExecutor()
    private val isDownloadingApk = AtomicBoolean(false)

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        configureWindowChrome()

        val delegateHandler = WebViewAssetLoader.AssetsPathHandler(this)
        val wwwHandler = WwwAssetsPathHandler(this, delegateHandler)
        assetLoader = WebViewAssetLoader.Builder()
            .setDomain(APP_ASSETS_DOMAIN)
            .setHttpAllowed(true)
            .addPathHandler("/assets/", wwwHandler)
            .addPathHandler("/", wwwHandler)
            .build()

        if (BuildConfig.DEBUG) {
            WebView.setWebContentsDebuggingEnabled(true)
        }

        webView = WebView(this).apply {
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            setBackgroundColor(Color.parseColor(LIGHT_BG_HEX))
            overScrollMode = View.OVER_SCROLL_NEVER
            setLayerType(View.LAYER_TYPE_HARDWARE, null)

            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                setSupportZoom(false)
                builtInZoomControls = false
                displayZoomControls = false
                useWideViewPort = true
                loadWithOverviewMode = true
                mediaPlaybackRequiresUserGesture = false
                mixedContentMode = WebSettings.MIXED_CONTENT_ALWAYS_ALLOW
                allowFileAccess = false
                allowContentAccess = false
            }

            webChromeClient = WebChromeClient()
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest,
                ): WebResourceResponse? {
                    return assetLoader.shouldInterceptRequest(request.url)
                }

                override fun shouldOverrideUrlLoading(
                    view: WebView,
                    request: WebResourceRequest,
                ): Boolean {
                    val uri = request.url
                    if (uri.host == APP_ASSETS_DOMAIN) {
                        return false
                    }
                    return try {
                        startActivity(Intent(Intent.ACTION_VIEW, uri))
                        true
                    } catch (_: Exception) {
                        false
                    }
                }
            }

            addJavascriptInterface(VeloAndroidBridge(), JS_BRIDGE_NAME)
        }

        setContentView(webView)

        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    webView.evaluateJavascript(
                        "window.dispatchEvent(new CustomEvent('velodesk:android-back'))",
                        null,
                    )
                }
            },
        )

        webView.loadUrl(ENTRY_URL)
    }

    private fun configureWindowChrome() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }

        applyStatusBarDark(false)
    }

    private fun applyStatusBarDark(dark: Boolean) {
        val bgColor = Color.parseColor(if (dark) DARK_BG_HEX else LIGHT_BG_HEX)
        window.decorView.setBackgroundColor(bgColor)
        @Suppress("DEPRECATION")
        window.statusBarColor = bgColor
        @Suppress("DEPRECATION")
        window.navigationBarColor = bgColor

        if (::webView.isInitialized) {
            webView.setBackgroundColor(bgColor)
        }

        val controller = WindowCompat.getInsetsController(window, window.decorView)
        controller.isAppearanceLightStatusBars = !dark
        controller.isAppearanceLightNavigationBars = !dark
    }

    private fun applyImmersive(enabled: Boolean) {
        immersiveEnabled = enabled
        applyStatusBarDark(enabled)
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (enabled) {
            controller.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            controller.show(WindowInsetsCompat.Type.systemBars())
        }
    }

    override fun onPause() {
        wasPaused = true
        super.onPause()
    }

    override fun onResume() {
        super.onResume()
        if (wasPaused) {
            wasPaused = false
            if (immersiveEnabled) {
                applyImmersive(true)
            }
            if (::webView.isInitialized) {
                webView.evaluateJavascript(
                    "window.dispatchEvent(new CustomEvent('velodesk:android-resume'))",
                    null,
                )
            }
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && immersiveEnabled) {
            applyImmersive(true)
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
    }

    override fun onDestroy() {
        updateExecutor.shutdownNow()
        if (::webView.isInitialized) {
            webView.removeJavascriptInterface(JS_BRIDGE_NAME)
            webView.stopLoading()
            webView.destroy()
        }
        super.onDestroy()
    }

    inner class VeloAndroidBridge {
        private val prefs = getSharedPreferences(STORAGE_PREFS_NAME, Context.MODE_PRIVATE)

        @JavascriptInterface
        fun setImmersive(enabled: Boolean) {
            runOnUiThread {
                applyImmersive(enabled)
            }
        }

        @JavascriptInterface
        fun setStatusBarDark(dark: Boolean) {
            runOnUiThread {
                applyStatusBarDark(dark)
            }
        }

        @JavascriptInterface
        fun setOrientation(mode: String) {
            val target = when (mode.lowercase()) {
                "landscape" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
                "auto" -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
                else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
            runOnUiThread {
                requestedOrientation = target
            }
        }

        @JavascriptInterface
        fun setKeepScreenOn(enabled: Boolean) {
            runOnUiThread {
                if (enabled) {
                    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                } else {
                    window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                }
            }
        }

        @JavascriptInterface
        fun getClipboardText(): String {
            val read = {
                try {
                    val manager = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    val clip = manager?.primaryClip
                    if (clip != null && clip.itemCount > 0) {
                        clip.getItemAt(0).coerceToText(this@MainActivity)?.toString() ?: ""
                    } else {
                        ""
                    }
                } catch (_: Exception) {
                    ""
                }
            }
            if (Looper.myLooper() == Looper.getMainLooper()) {
                return read()
            }
            val result = AtomicReference("")
            val latch = CountDownLatch(1)
            runOnUiThread {
                try {
                    result.set(read())
                } finally {
                    latch.countDown()
                }
            }
            latch.await(1500, TimeUnit.MILLISECONDS)
            return result.get()
        }

        @JavascriptInterface
        fun setClipboardText(text: String) {
            runOnUiThread {
                try {
                    val manager = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    manager?.setPrimaryClip(ClipData.newPlainText("VeloDesk", text))
                } catch (_: Exception) {
                    // Ignore clipboard write failures when backgrounded.
                }
            }
        }

        @JavascriptInterface
        fun loadStorage(key: String): String {
            return prefs.getString(key, "") ?: ""
        }

        @JavascriptInterface
        fun saveStorage(key: String, value: String) {
            prefs.edit().putString(key, value).apply()
        }

        @JavascriptInterface
        fun isAndroidNative(): Boolean = true

        @JavascriptInterface
        fun getAppVersion(): String = BuildConfig.VERSION_NAME

        @JavascriptInterface
        fun downloadAndInstallApk(url: String, fileName: String) {
            if (!isDownloadingApk.compareAndSet(false, true)) {
                dispatchUpdateProgress("downloading", 0, "已有安装包正在下载中...")
                return
            }

            val trimmedUrl = url.trim()
            if (!trimmedUrl.startsWith("https://", ignoreCase = true) &&
                !trimmedUrl.startsWith("http://", ignoreCase = true)
            ) {
                isDownloadingApk.set(false)
                dispatchUpdateProgress("error", 0, "无效的下载地址")
                return
            }

            val rawName = fileName.trim().substringAfterLast('/').substringAfterLast('\\')
            val safeName = if (rawName.isNotEmpty()) {
                rawName.replace(Regex("[^A-Za-z0-9._-]"), "_")
            } else {
                "VeloDesk-update.apk"
            }

            updateExecutor.execute {
                var conn: HttpURLConnection? = null
                try {
                    dispatchUpdateProgress("downloading", 0, "正在连接下载服务器...")
                    var currentUrl = URL(trimmedUrl)
                    var redirectCount = 0

                    while (true) {
                        val candidate = (currentUrl.openConnection() as HttpURLConnection).apply {
                            instanceFollowRedirects = false
                            connectTimeout = 15000
                            readTimeout = 30000
                            requestMethod = "GET"
                            setRequestProperty("User-Agent", "VeloDesk-Android/${BuildConfig.VERSION_NAME}")
                            setRequestProperty("Accept", "application/octet-stream,*/*")
                        }
                        val code = candidate.responseCode
                        if (code in 300..308 && code != 304) {
                            val location = candidate.getHeaderField("Location")
                            candidate.disconnect()
                            if (location.isNullOrBlank()) {
                                throw IOException("重定向响应缺少 Location ($code)")
                            }
                            if (redirectCount >= MAX_UPDATE_REDIRECTS) {
                                throw IOException("重定向次数超过 $MAX_UPDATE_REDIRECTS 次")
                            }
                            redirectCount += 1
                            currentUrl = URL(currentUrl, location)
                            continue
                        }
                        conn = candidate
                        break
                    }

                    val activeConn = conn ?: throw IOException("无法建立下载连接")
                    val statusCode = activeConn.responseCode
                    if (statusCode !in 200..299) {
                        throw IOException("服务器返回 HTTP $statusCode")
                    }

                    val updatesDir = File(cacheDir, "updates").apply { mkdirs() }
                    val targetFile = File(updatesDir, safeName)
                    val tempFile = File(updatesDir, "$safeName.part")
                    if (tempFile.exists()) {
                        tempFile.delete()
                    }

                    val totalBytes = activeConn.contentLengthLong
                    var downloadedBytes = 0L
                    var lastPercent = -1
                    var lastEmitMs = 0L

                    activeConn.inputStream.use { input ->
                        FileOutputStream(tempFile).use { output ->
                            val buf = ByteArray(16 * 1024)
                            while (true) {
                                val read = input.read(buf)
                                if (read <= 0) break
                                output.write(buf, 0, read)
                                downloadedBytes += read

                                val now = System.currentTimeMillis()
                                val percent = if (totalBytes > 0L) {
                                    ((downloadedBytes * 100L) / totalBytes).toInt().coerceIn(0, 99)
                                } else {
                                    0
                                }
                                if (percent != lastPercent && (percent - lastPercent >= 2 || now - lastEmitMs >= 150)) {
                                    lastPercent = percent
                                    lastEmitMs = now
                                    val mbText = String.format("%.1f MB", downloadedBytes / (1024.0 * 1024.0))
                                    val msg = if (totalBytes > 0L) {
                                        val totalMb = String.format("%.1f MB", totalBytes / (1024.0 * 1024.0))
                                        "正在下载 APK ($mbText / $totalMb)"
                                    } else {
                                        "正在下载 APK ($mbText)"
                                    }
                                    dispatchUpdateProgress("downloading", percent, msg)
                                }
                            }
                            output.flush()
                        }
                    }

                    if (targetFile.exists()) {
                        targetFile.delete()
                    }
                    if (!tempFile.renameTo(targetFile)) {
                        tempFile.copyTo(targetFile, overwrite = true)
                        tempFile.delete()
                    }

                    dispatchUpdateProgress("installing", 100, "下载完成，正在调起系统安装器...")

                    val apkUri = FileProvider.getUriForFile(
                        this@MainActivity,
                        "${BuildConfig.APPLICATION_ID}.fileprovider",
                        targetFile,
                    )
                    val installIntent = Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(apkUri, "application/vnd.android.package-archive")
                        addFlags(
                            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK,
                        )
                    }
                    runOnUiThread {
                        try {
                            startActivity(installIntent)
                        } catch (ex: Exception) {
                            dispatchUpdateProgress(
                                "error",
                                0,
                                "无法打开安装器：${ex.message ?: "请检查应用安装权限"}",
                            )
                        }
                    }
                } catch (ex: Exception) {
                    dispatchUpdateProgress(
                        "error",
                        0,
                        "下载失败：${ex.message ?: "网络异常"}",
                    )
                } finally {
                    conn?.disconnect()
                    isDownloadingApk.set(false)
                }
            }
        }
    }

    private fun dispatchUpdateProgress(status: String, percent: Int, message: String) {
        val payload = JSONObject().apply {
            put("status", status)
            put("percent", percent)
            put("message", message)
        }.toString()
        runOnUiThread {
            if (!isDestroyed && !isFinishing && ::webView.isInitialized) {
                webView.evaluateJavascript(
                    "window.dispatchEvent(new CustomEvent('velodesk:update-progress', { detail: $payload }))",
                    null,
                )
            }
        }
    }

    private class WwwAssetsPathHandler(
        private val context: Context,
        private val delegate: WebViewAssetLoader.AssetsPathHandler,
    ) : WebViewAssetLoader.PathHandler {

        override fun handle(path: String): WebResourceResponse? {
            val clean = path.trimStart('/')
            if (clean.contains("..")) {
                return WebResourceResponse(null, null, null)
            }
            val candidates = if (clean.isEmpty()) {
                listOf("www/index.html")
            } else {
                listOf("www/$clean", "www/assets/$clean")
            }
            for (candidate in candidates) {
                if (assetExists(candidate)) {
                    return delegate.handle(candidate)
                }
            }
            return delegate.handle("www/$clean")
        }

        private fun assetExists(assetPath: String): Boolean {
            return try {
                context.assets.open(assetPath).close()
                true
            } catch (_: IOException) {
                false
            }
        }
    }

    companion object {
        private const val APP_ASSETS_DOMAIN = "localhost"
        private const val ENTRY_URL =
            "http://$APP_ASSETS_DOMAIN/assets/index.html?platform=android"
        private const val LIGHT_BG_HEX = "#F4F6F9"
        private const val DARK_BG_HEX = "#000000"
        private const val JS_BRIDGE_NAME = "VeloAndroid"
        private const val STORAGE_PREFS_NAME = "velodesk_storage"
        private const val MAX_UPDATE_REDIRECTS = 5
    }
}
