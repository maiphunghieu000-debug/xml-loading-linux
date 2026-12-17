fn main() {
    if let Ok(current_path) = std::env::var("PATH") {
        let extra = r"C:\Users\maiph\.llvm-mingw\llvm-mingw-20261104-ucrt-x86_64\bin;C:\Users\maiph\.winres-bin";
        std::env::set_var("PATH", format!("{};{}", extra, current_path));
    }
    tauri_build::build()
}
