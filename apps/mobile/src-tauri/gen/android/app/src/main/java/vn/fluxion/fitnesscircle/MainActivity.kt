package vn.fluxion.fitnesscircle

import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  /**
   * Tauri listens for Back only in the first activity of the process. After the app was left and opened again, Back
   * would close it from every screen.
   */
  override val handleBackNavigation: Boolean = true

  private var page: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    page = webView
  }

  /**
   * The process can live on after this screen, and Tauri never destroys its WebView. The old page would then stay
   * in memory with everything it showed, also after signing out.
   */
  override fun onDestroy() {
    super.onDestroy()
    page?.let {
      (it.parent as? ViewGroup)?.removeView(it)
      it.destroy()
    }
    page = null
  }
}
