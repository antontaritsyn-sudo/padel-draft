package app.sundaypadel.draft

import android.os.Bundle
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  // Подключаем мост «Поделиться» к веб-интерфейсу (window.AndroidShare).
  override fun onWebViewCreate(webView: WebView) {
    webView.addJavascriptInterface(ShareBridge(this), "AndroidShare")
  }
}
