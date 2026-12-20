//! Builds the binary layout of an in-memory Win32 dialog template (DLGTEMPLATE).
//!
//! Pure data: no Win32 calls and no Win32 types. The output is a sequence of 16-bit words, which
//! is what `DialogBoxIndirectParamW` reads. Layout follows the DLGTEMPLATE and DLGITEMTEMPLATE
//! documentation for non-extended dialogs. Each DLGITEMTEMPLATE starts on a DWORD boundary.

/// Predefined control class used by a dialog item. Values are the standard ordinals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemClass {
    Button,
    Edit,
    Static,
}

impl ItemClass {
    const fn ordinal(self) -> u16 {
        match self {
            Self::Button => 0x0080,
            Self::Edit => 0x0081,
            Self::Static => 0x0082,
        }
    }
}

/// One control in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogItem {
    pub style: u32,
    pub ex_style: u32,
    pub x: i16,
    pub y: i16,
    pub cx: i16,
    pub cy: i16,
    pub id: u16,
    pub class: ItemClass,
    pub title: String,
}

/// The whole dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogSpec {
    pub style: u32,
    pub ex_style: u32,
    pub x: i16,
    pub y: i16,
    pub cx: i16,
    pub cy: i16,
    pub title: String,
    /// Written only when `style` includes `DS_SETFONT` (0x40).
    pub font_size: u16,
    pub font_name: String,
    pub items: Vec<DialogItem>,
}

/// Style bit that makes the template carry a font size and face name.
pub const DS_SETFONT: u32 = 0x40;

/// Serialize a dialog into 16-bit words, ready for `DialogBoxIndirectParamW`.
pub fn build_dialog_template(spec: &DialogSpec) -> Vec<u16> {
    let mut words = Vec::new();
    push_dword(&mut words, spec.style);
    push_dword(&mut words, spec.ex_style);
    debug_assert!(spec.items.len() <= usize::from(u16::MAX));
    words.push(spec.items.len() as u16);
    push_geometry(&mut words, spec.x, spec.y, spec.cx, spec.cy);
    words.push(0); // no menu
    words.push(0); // default dialog window class
    push_string(&mut words, &spec.title);
    if spec.style & DS_SETFONT != 0 {
        words.push(spec.font_size);
        push_string(&mut words, &spec.font_name);
    }
    for item in &spec.items {
        align_dword(&mut words);
        push_dword(&mut words, item.style);
        push_dword(&mut words, item.ex_style);
        push_geometry(&mut words, item.x, item.y, item.cx, item.cy);
        words.push(item.id);
        // 0xFFFF introduces a predefined class ordinal instead of a class name.
        words.push(0xFFFF);
        words.push(item.class.ordinal());
        push_string(&mut words, &item.title);
        words.push(0); // no creation data
    }
    words
}

fn push_dword(words: &mut Vec<u16>, value: u32) {
    // Little-endian: low word first.
    words.push(value as u16);
    words.push((value >> 16) as u16);
}

fn push_geometry(words: &mut Vec<u16>, x: i16, y: i16, cx: i16, cy: i16) {
    for value in [x, y, cx, cy] {
        words.push(value as u16);
    }
}

fn push_string(words: &mut Vec<u16>, text: &str) {
    words.extend(text.encode_utf16());
    words.push(0);
}

fn align_dword(words: &mut Vec<u16>) {
    if words.len() % 2 == 1 {
        words.push(0);
    }
}

/// Offset of the application data slot of a dialog, for `GetWindowLongPtrW`/`SetWindowLongPtrW`
/// (`DWLP_USER`). Dialogs keep the result slot and the dialog procedure slot before it, each one
/// pointer-sized. Using the 32-bit `DWL_USER` value (8) on 64-bit Windows overwrites the dialog
/// procedure.
pub fn dialog_user_data_offset() -> usize {
    2 * std::mem::size_of::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_CHILD_VISIBLE: u32 = 0x5000_0000;
    const BS_DEFPUSHBUTTON: u32 = 0x0001;
    const WS_TABSTOP: u32 = 0x0001_0000;

    fn sample_spec() -> DialogSpec {
        DialogSpec {
            style: WS_POPUP | WS_CAPTION | DS_SETFONT,
            ex_style: 0,
            x: 10,
            y: 20,
            cx: 180,
            cy: 60,
            title: "Go to Line".to_string(),
            font_size: 8,
            font_name: "MS Shell Dlg".to_string(),
            items: vec![
                DialogItem {
                    style: WS_CHILD_VISIBLE,
                    ex_style: 0,
                    x: 7,
                    y: 8,
                    cx: 166,
                    cy: 10,
                    id: 0xFFFF,
                    class: ItemClass::Static,
                    title: "Line (1 to 3):".to_string(),
                },
                DialogItem {
                    style: WS_CHILD_VISIBLE | WS_TABSTOP,
                    ex_style: 0,
                    x: 7,
                    y: 22,
                    cx: 166,
                    cy: 14,
                    id: 100,
                    class: ItemClass::Edit,
                    title: String::new(),
                },
                DialogItem {
                    style: WS_CHILD_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
                    ex_style: 0,
                    x: 60,
                    y: 42,
                    cx: 50,
                    cy: 14,
                    id: 1,
                    class: ItemClass::Button,
                    title: "OK".to_string(),
                },
            ],
        }
    }

    /// Minimal reader that walks the template exactly as the dialog manager does.
    struct Reader<'a> {
        words: &'a [u16],
        position: usize,
    }

    impl<'a> Reader<'a> {
        fn word(&mut self) -> u16 {
            let value = self.words[self.position];
            self.position += 1;
            value
        }

        fn dword(&mut self) -> u32 {
            let low = u32::from(self.word());
            let high = u32::from(self.word());
            low | (high << 16)
        }

        fn short(&mut self) -> i16 {
            self.word() as i16
        }

        fn string(&mut self) -> String {
            let mut units = Vec::new();
            loop {
                let unit = self.word();
                if unit == 0 {
                    break;
                }
                units.push(unit);
            }
            String::from_utf16(&units).expect("valid UTF-16 string")
        }

        fn align_dword(&mut self) {
            if self.position % 2 == 1 {
                assert_eq!(self.word(), 0, "alignment padding must be zero");
            }
        }
    }

    fn read_item(reader: &mut Reader<'_>) -> DialogItem {
        reader.align_dword();
        let style = reader.dword();
        let ex_style = reader.dword();
        let x = reader.short();
        let y = reader.short();
        let cx = reader.short();
        let cy = reader.short();
        let id = reader.word();
        let class = if reader.words[reader.position] == 0xFFFF {
            reader.word();
            match reader.word() {
                0x0080 => ItemClass::Button,
                0x0081 => ItemClass::Edit,
                0x0082 => ItemClass::Static,
                other => panic!("unexpected class ordinal {other:#x}"),
            }
        } else {
            panic!("items in this test use ordinal classes");
        };
        let title = reader.string();
        let creation_data_length = reader.word();
        assert_eq!(creation_data_length, 0, "no creation data is written");
        DialogItem {
            style,
            ex_style,
            x,
            y,
            cx,
            cy,
            id,
            class,
            title,
        }
    }

    #[test]
    fn header_contains_style_item_count_and_geometry() {
        let spec = sample_spec();
        let words = build_dialog_template(&spec);
        let mut reader = Reader {
            words: &words,
            position: 0,
        };
        assert_eq!(reader.dword(), spec.style);
        assert_eq!(reader.dword(), spec.ex_style);
        assert_eq!(reader.word(), 3, "item count");
        assert_eq!(reader.short(), spec.x);
        assert_eq!(reader.short(), spec.y);
        assert_eq!(reader.short(), spec.cx);
        assert_eq!(reader.short(), spec.cy);
        assert_eq!(reader.word(), 0, "no menu");
        assert_eq!(reader.word(), 0, "default dialog class");
        assert_eq!(reader.string(), "Go to Line");
    }

    #[test]
    fn font_is_written_only_when_ds_setfont_is_set() {
        let spec = sample_spec();
        let with_font = build_dialog_template(&spec);
        let mut without = spec.clone();
        without.style &= !DS_SETFONT;
        let without_font = build_dialog_template(&without);
        assert!(with_font.len() > without_font.len());

        let mut reader = Reader {
            words: &with_font,
            position: 11,
        };
        assert_eq!(reader.string(), "Go to Line");
        assert_eq!(reader.word(), 8, "point size");
        assert_eq!(reader.string(), "MS Shell Dlg");
    }

    #[test]
    fn items_round_trip_through_the_reader_and_fill_the_template_exactly() {
        let spec = sample_spec();
        let words = build_dialog_template(&spec);
        let mut reader = Reader {
            words: &words,
            position: 11,
        };
        reader.string();
        reader.word(); // point size
        reader.string(); // typeface

        let items: Vec<DialogItem> = (0..spec.items.len())
            .map(|_| read_item(&mut reader))
            .collect();

        assert_eq!(items, spec.items);
        assert_eq!(reader.position, words.len(), "no trailing words");
    }

    #[test]
    fn every_item_starts_on_a_dword_boundary() {
        let spec = sample_spec();
        let words = build_dialog_template(&spec);
        let mut reader = Reader {
            words: &words,
            position: 11,
        };
        reader.string();
        reader.word();
        reader.string();
        for _ in &spec.items {
            reader.align_dword();
            assert_eq!(
                reader.position % 2,
                0,
                "item must start at a DWORD boundary"
            );
            read_item(&mut reader);
        }
    }

    #[test]
    fn empty_dialog_is_just_a_header() {
        let spec = DialogSpec {
            style: WS_POPUP,
            ex_style: 0,
            x: 0,
            y: 0,
            cx: 1,
            cy: 1,
            title: String::new(),
            font_size: 0,
            font_name: String::new(),
            items: Vec::new(),
        };
        let words = build_dialog_template(&spec);
        // style(2) exstyle(2) cdit(1) geometry(4) menu(1) class(1) empty title(1)
        assert_eq!(words.len(), 12);
        assert_eq!(words[4], 0);
    }

    #[test]
    fn dialog_user_data_slot_follows_the_result_and_procedure_slots() {
        // DWLP_MSGRESULT is 0, DWLP_DLGPROC is one pointer later, DWLP_USER one more.
        assert_eq!(dialog_user_data_offset(), 2 * std::mem::size_of::<usize>());
    }

    #[test]
    fn dialog_user_data_slot_is_not_the_dialog_procedure_slot() {
        // The dialog procedure slot is one pointer after the result slot.
        assert_ne!(dialog_user_data_offset(), std::mem::size_of::<usize>());
        assert!(dialog_user_data_offset() > std::mem::size_of::<usize>());
    }

    #[test]
    fn non_ascii_title_is_encoded_as_utf16() {
        let mut spec = sample_spec();
        spec.title = "Ir a línea 😀".to_string();
        let words = build_dialog_template(&spec);
        let mut reader = Reader {
            words: &words,
            position: 11,
        };
        assert_eq!(reader.string(), "Ir a línea 😀");
    }
}
