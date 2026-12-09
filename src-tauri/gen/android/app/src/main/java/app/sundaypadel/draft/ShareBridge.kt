package app.sundaypadel.draft

import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Base64
import android.webkit.JavascriptInterface
import androidx.core.content.FileProvider
import java.io.File

/**
 * Мост для веб-интерфейса: в WebView Android нет меню «Поделиться» и скачивания по ссылке,
 * поэтому картинку с итогами отправляем и сохраняем средствами системы.
 */
class ShareBridge(private val activity: Activity) {

    /** Открывает системное меню «Поделиться» с PNG-картинкой. */
    @JavascriptInterface
    fun shareImage(base64: String, fileName: String, title: String): Boolean {
        return try {
            val bytes = Base64.decode(base64, Base64.DEFAULT)
            val dir = File(activity.cacheDir, "share").apply { mkdirs() }
            val file = File(dir, fileName)
            file.writeBytes(bytes)
            val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "image/png"
                putExtra(Intent.EXTRA_STREAM, uri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            activity.runOnUiThread { activity.startActivity(Intent.createChooser(send, title)) }
            true
        } catch (e: Exception) {
            false
        }
    }

    /** Сохраняет PNG в галерею (Pictures/Sunday Padel). Работает на Android 10 и новее. */
    @JavascriptInterface
    fun saveImage(base64: String, fileName: String): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return false
        return try {
            val bytes = Base64.decode(base64, Base64.DEFAULT)
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/Sunday Padel")
            }
            val uri = activity.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return false
            activity.contentResolver.openOutputStream(uri)?.use { it.write(bytes) } ?: return false
            true
        } catch (e: Exception) {
            false
        }
    }
}
