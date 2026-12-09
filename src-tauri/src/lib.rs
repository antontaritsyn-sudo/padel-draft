// Оболочка приложения: открывает собранный веб-интерфейс (padel-app) в системном WebView.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("не удалось запустить Sunday Padel");
}
