//! Changes the text of a record, line by line.

use crate::UnoSystem;

pub fn run(sys: &mut UnoSystem, name: &str) {
    let mut text = [0u8; milo_os::store::MAX_BODY];
    let mut len = 0usize;
    if let Some(rec) = sys.store.show(name) {
        let b = rec.body().as_bytes();
        len = b.len().min(text.len());
        text[..len].copy_from_slice(&b[..len]);
    }
    uno::println!("editing '{name}' (commands: :save, :quit, :show, :clear)");
    let mut line_buf = [0u8; 160];
    loop {
        uno::print!("edit> ");
        let line = uno::read_line(&mut line_buf);
        match line.trim() {
            ":quit" => {
                uno::println!("closed editor");
                break;
            }
            ":save" => {
                let s = core::str::from_utf8(&text[..len]).unwrap_or("");
                match sys.store.keep(name, s) {
                    Ok(()) => uno::println!("saved '{name}' ({len} bytes)"),
                    Err(e) => uno::println!("save error: {e:?}"),
                }
            }
            ":show" => {
                let s = core::str::from_utf8(&text[..len]).unwrap_or("");
                uno::println!("{s}");
            }
            ":clear" => {
                len = 0;
                uno::println!("buffer cleared");
            }
            _ => {
                let bytes = line.as_bytes();
                let sep = if len > 0 && len < text.len() { 1 } else { 0 };
                if len + sep + bytes.len() <= text.len() {
                    if sep == 1 {
                        text[len] = b' ';
                        len += 1;
                    }
                    text[len..len + bytes.len()].copy_from_slice(bytes);
                    len += bytes.len();
                } else {
                    uno::println!("buffer full (max {} bytes)", text.len());
                }
            }
        }
    }
}
