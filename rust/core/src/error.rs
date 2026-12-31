/// Why a file could not be opened. The words are the Mac app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError { Unreadable, Unsupported, Empty, Locked, Scanned, Garbled, OldWord, Damaged }

impl ImportError {
    /// The name the tests and the Swift engine know it by.
    pub fn name(self) -> &'static str {
        use ImportError::*;
        match self { Unreadable => "unreadable", Unsupported => "unsupported", Empty => "empty", Locked => "locked", Scanned => "scanned", Garbled => "garbled", OldWord => "oldWord", Damaged => "damaged" }
    }
    pub fn arabic(self) -> &'static str {
        use ImportError::*;
        match self {
            Locked => "الملف محمي بكلمة مرور. احفظ نسخة منه بلا حماية ثم أعد المحاولة.",
            Scanned => "الصفحات صور ممسوحة ضوئيًا، ولا نص فيها يمكن قراءته. استورد ملف وورد الأصلي إن وُجد.",
            Garbled => "البرنامج الذي صنع هذا الملف خزّن حروفًا خاطئة خلف الشكل الظاهر، فلا يمكن استخراج النص بأمان. استورد ملف وورد الأصلي بدلًا منه.",
            OldWord => "هذا ملف بصيغة قديمة (doc أو rtf). افتحه في وورد واحفظه بصيغة docx ثم أعد المحاولة.",
            Damaged => "جزء من الملف مفقود، فقد يكون تنزيله لم يكتمل. نزّله مرة أخرى ثم أعد المحاولة.",
            Empty => "لم يُعثر على نص سيناريو في الملف.",
            Unreadable | Unsupported => "الملف تالف أو بصيغة لا يعرفها ورق.",
        }
    }
    pub fn english(self) -> &'static str {
        use ImportError::*;
        match self {
            Locked => "It is protected with a password. Save a copy without protection, then try again.",
            Scanned => "Its pages are scanned pictures, with no text to read. Import the original Word file if there is one.",
            Garbled => "The program that made this file stored the wrong letters behind the pages, so the text can’t be read safely. Import the original Word file instead.",
            OldWord => "This is an old kind of file (doc or rtf). Open it in Word, save it as docx, then try again.",
            Damaged => "Part of the file is missing, perhaps because a download didn’t finish. Get it again, then try once more.",
            Empty => "No script text was found in it.",
            Unreadable | Unsupported => "It is damaged, or in a format Waraq doesn’t know.",
        }
    }
}
