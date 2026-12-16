//! Swift `Character` (Rust `char`) properties.

/// Swift `Character` properties on `char`.
pub trait SwiftCharacter {
    /// Swift `isNumber`.
    fn isNumber(&self) -> bool;
    /// Swift `isLetter`.
    fn isLetter(&self) -> bool;
    /// Swift `isWhitespace`.
    fn isWhitespace(&self) -> bool;
    /// Swift `isNewline`.
    fn isNewline(&self) -> bool;
    /// Swift `isUppercase`.
    fn isUppercase(&self) -> bool;
    /// Swift `isLowercase`.
    fn isLowercase(&self) -> bool;
    /// Swift `isPunctuation`.
    fn isPunctuation(&self) -> bool;
    /// Swift `isASCII`.
    fn isASCII(&self) -> bool;
    /// Swift `isHexDigit`.
    fn isHexDigit(&self) -> bool;
    /// Swift `asciiValue` (`UInt8?`).
    fn asciiValue(&self) -> Option<u8>;
    /// Swift `wholeNumberValue` (`Int?`), for the decimal digits 0–9.
    fn wholeNumberValue(&self) -> Option<i64>;
    /// Swift `hexDigitValue` (`Int?`).
    fn hexDigitValue(&self) -> Option<i64>;
    /// Swift `uppercased()` (a `String`, because some characters expand).
    fn uppercased(&self) -> String;
    /// Swift `lowercased()`.
    fn lowercased(&self) -> String;
}

impl SwiftCharacter for char {
    fn isNumber(&self) -> bool {
        self.is_numeric()
    }
    fn isLetter(&self) -> bool {
        self.is_alphabetic()
    }
    fn isWhitespace(&self) -> bool {
        self.is_whitespace()
    }
    fn isNewline(&self) -> bool {
        matches!(self, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
    }
    fn isUppercase(&self) -> bool {
        self.is_uppercase()
    }
    fn isLowercase(&self) -> bool {
        self.is_lowercase()
    }
    fn isPunctuation(&self) -> bool {
        self.is_ascii_punctuation()
    }
    fn isASCII(&self) -> bool {
        self.is_ascii()
    }
    fn isHexDigit(&self) -> bool {
        self.is_ascii_hexdigit()
    }
    fn asciiValue(&self) -> Option<u8> {
        self.is_ascii().then_some(*self as u8)
    }
    fn wholeNumberValue(&self) -> Option<i64> {
        self.to_digit(10).map(i64::from)
    }
    fn hexDigitValue(&self) -> Option<i64> {
        self.to_digit(16).map(i64::from)
    }
    fn uppercased(&self) -> String {
        self.to_uppercase().collect()
    }
    fn lowercased(&self) -> String {
        self.to_lowercase().collect()
    }
}
