/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The `NSCharacterSet` class cluster, including `NSMutableCharacterSet`.

use super::{ns_string, unichar, NSRange, NSUInteger};
use crate::objc::{
    autorelease, id, msg, msg_class, objc_classes, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

// Unicode General Category Zs and CHARACTER TABULATION (U+0009).
const WHITESPACE_CHARACTERS: [char; 18] = [
    '\u{0020}', '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
    '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200A}', '\u{202F}', '\u{205F}',
    '\u{3000}', '\u{0009}',
];
// The newline characters (U+000A - U+000D, U+0085, U+2028, and U+2029).
const NEWLINE_CHARACTERS: [char; 7] = [
    '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}', '\u{0085}', '\u{2028}', '\u{2029}',
];

// Unicode General Category Cc and Cf.
// TODO: This is not actually the full list of characters in Cc and Cf, but
// these are the ones reported from a simulator run with all `unichar`s. This
// excludes characters outside the BMP, which would only be needed when we
// support -longCharacterIsMember:.
const CONTROL_CHARACTERS: [char; 99] = [
    '\u{0000}', '\u{0001}', '\u{0002}', '\u{0003}', '\u{0004}', '\u{0005}', '\u{0006}', '\u{0007}',
    '\u{0008}', '\u{0009}', '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}', '\u{000E}', '\u{000F}',
    '\u{0010}', '\u{0011}', '\u{0012}', '\u{0013}', '\u{0014}', '\u{0015}', '\u{0016}', '\u{0017}',
    '\u{0018}', '\u{0019}', '\u{001A}', '\u{001B}', '\u{001C}', '\u{001D}', '\u{001E}', '\u{001F}',
    '\u{007F}', '\u{0080}', '\u{0081}', '\u{0082}', '\u{0083}', '\u{0084}', '\u{0085}', '\u{0086}',
    '\u{0087}', '\u{0088}', '\u{0089}', '\u{008A}', '\u{008B}', '\u{008C}', '\u{008D}', '\u{008E}',
    '\u{008F}', '\u{0090}', '\u{0091}', '\u{0092}', '\u{0093}', '\u{0094}', '\u{0095}', '\u{0096}',
    '\u{0097}', '\u{0098}', '\u{0099}', '\u{009A}', '\u{009B}', '\u{009C}', '\u{009D}', '\u{009E}',
    '\u{009F}', '\u{00AD}', '\u{0600}', '\u{0601}', '\u{0602}', '\u{0603}', '\u{06DD}', '\u{070F}',
    '\u{17B4}', '\u{17B5}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{200E}', '\u{200F}', '\u{202A}',
    '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}', '\u{2060}', '\u{2061}', '\u{2062}', '\u{2063}',
    '\u{2064}', '\u{206A}', '\u{206B}', '\u{206C}', '\u{206D}', '\u{206E}', '\u{206F}', '\u{FEFF}',
    '\u{FFF9}', '\u{FFFA}', '\u{FFFB}',
];

// The primitive characterIsMember: takes a UTF-16 code unit. A bitmap
// bounds the cost of inverted sets and wide unions to 8 KiB per set.
#[derive(Clone)]
struct CharacterSetHostObject {
    words: Box<[u64]>,
}
impl HostObject for CharacterSetHostObject {}

impl Default for CharacterSetHostObject {
    fn default() -> Self {
        Self {
            words: vec![0; 65536 / 64].into_boxed_slice(),
        }
    }
}

impl CharacterSetHostObject {
    fn member(&self, c: unichar) -> bool {
        self.words[usize::from(c) / 64] & (1u64 << (c % 64)) != 0
    }

    fn change(&mut self, c: unichar, add: bool) {
        let word = &mut self.words[usize::from(c) / 64];
        let bit = 1u64 << (c % 64);
        if add {
            *word |= bit;
        } else {
            *word &= !bit;
        }
    }

    fn change_range(&mut self, range: NSRange, add: bool) {
        let end = range.location.saturating_add(range.length).min(65536);
        for c in range.location..end {
            self.change(c as unichar, add);
        }
    }

    fn invert(&mut self) {
        for word in self.words.iter_mut() {
            *word = !*word;
        }
    }

    fn combine(&mut self, rhs: &Self, union: bool) {
        for (lhs, &r) in self.words.iter_mut().zip(rhs.words.iter()) {
            if union {
                *lhs |= r;
            } else {
                *lhs &= r;
            }
        }
    }

    fn digits() -> Self {
        // General category Nd in the BMP. is_numeric() includes fractions,
        // superscripts and Roman numerals, which aren't decimal digits.
        let mut set = Self::default();
        for zero in [
            0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66,
            0x0ce6, 0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946,
            0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0,
            0xa9f0, 0xaa50, 0xabf0, 0xff10,
        ] {
            for c in zero..zero + 10 {
                set.change(c, true);
            }
        }
        set
    }

    fn from_chars(chars: impl Iterator<Item = char>) -> Self {
        let mut set = Self::default();
        for c in chars {
            set.change(unichar::try_from(c).unwrap(), true);
        }
        set
    }
}

fn make_set(env: &mut Environment, class: id, set: CharacterSetHostObject) -> id {
    let new: id = msg![env; class alloc];
    *env.objc.borrow_mut::<CharacterSetHostObject>(new) = set;
    autorelease(env, new)
}

fn copy_set(env: &mut Environment, this: id, mutable: bool, invert: bool) -> id {
    let mut set = env.objc.borrow::<CharacterSetHostObject>(this).clone();
    if invert {
        set.invert();
    }
    let name = if mutable {
        "_touchHLE_NSMutableCharacterSet"
    } else {
        "_touchHLE_NSCharacterSet"
    };
    let class = env.objc.get_known_class(name, &mut env.mem);
    env.objc.alloc_object(class, Box::new(set), &mut env.mem)
}

fn change_string(env: &mut Environment, this: id, string: id, add: bool) {
    let length: NSUInteger = msg![env; string length];
    for i in 0..length {
        let c = msg![env; string characterAtIndex:i];
        env.objc
            .borrow_mut::<CharacterSetHostObject>(this)
            .change(c, add);
    }
}

fn combine_sets(env: &mut Environment, this: id, other: id, union: bool) {
    if other == this {
        return;
    }
    let rhs = env.objc.borrow::<CharacterSetHostObject>(other).clone();
    env.objc
        .borrow_mut::<CharacterSetHostObject>(this)
        .combine(&rhs, union);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// NSCharacterSet is an abstract class. A subclass must provide:
// - (bool)characterIsMember:(unichar)character
// We can pick whichever subclass we want for the various alloc methods.
// For the time being, that will always be _touchHLE_NSCharacterSet.
@implementation NSCharacterSet: NSObject

+ (id)allocWithZone:(NSZonePtr)zone {
    // NSCharacterSet might be subclassed by something which needs
    // allocWithZone: to have the normal behaviour. Unimplemented: call
    // superclass alloc then.
    assert!(this == env.objc.get_known_class("NSCharacterSet", &mut env.mem));
    msg_class![env; _touchHLE_NSCharacterSet allocWithZone:zone]
}

+ (id)characterSetWithCharactersInString:(id)string {
    let mut set = CharacterSetHostObject::default();
    ns_string::for_each_code_unit(env, string, |_, c| set.change(c, true));
    make_set(env, this, set)
}

+ (id)characterSetWithRange:(NSRange)range {
    let mut set = CharacterSetHostObject::default();
    set.change_range(range, true);
    make_set(env, this, set)
}

+ (id)decimalDigitCharacterSet {
    make_set(env, this, CharacterSetHostObject::digits())
}

+ (id)alphanumericCharacterSet {
    static ALPHANUMERIC: std::sync::OnceLock<CharacterSetHostObject> = std::sync::OnceLock::new();
    let set = ALPHANUMERIC.get_or_init(|| {
        let chars = (0..=0xffff).filter_map(char::from_u32).filter(|c| c.is_alphanumeric());
        CharacterSetHostObject::from_chars(chars)
    });
    make_set(env, this, set.clone())
}

+ (id)newlineCharacterSet {
    make_set(env, this, CharacterSetHostObject::from_chars(NEWLINE_CHARACTERS.into_iter()))
}

+ (id)whitespaceCharacterSet {
    make_set(env, this, CharacterSetHostObject::from_chars(WHITESPACE_CHARACTERS.into_iter()))
}

+ (id)whitespaceAndNewlineCharacterSet {
    let chars = WHITESPACE_CHARACTERS.into_iter().chain(NEWLINE_CHARACTERS);
    make_set(env, this, CharacterSetHostObject::from_chars(chars))
}

+ (id)controlCharacterSet {
    make_set(env, this, CharacterSetHostObject::from_chars(CONTROL_CHARACTERS.into_iter()))
}

- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    copy_set(env, this, true, false)
}

- (bool)characterIsMember:(unichar)code_unit {
    env.objc.borrow::<CharacterSetHostObject>(this).member(code_unit)
}

- (id)invertedSet {
    let set = copy_set(env, this, false, true);
    autorelease(env, set)
}

@end

@implementation NSMutableCharacterSet: NSCharacterSet
+ (id)allocWithZone:(NSZonePtr)zone {
    assert!(this == env.objc.get_known_class("NSMutableCharacterSet", &mut env.mem));
    msg_class![env; _touchHLE_NSMutableCharacterSet allocWithZone:zone]
}

- (())addCharactersInString:(id)string {
    change_string(env, this, string, true)
}

- (())removeCharactersInString:(id)string {
    change_string(env, this, string, false)
}

- (())addCharactersInRange:(NSRange)range {
    env.objc.borrow_mut::<CharacterSetHostObject>(this).change_range(range, true)
}

- (())removeCharactersInRange:(NSRange)range {
    env.objc.borrow_mut::<CharacterSetHostObject>(this).change_range(range, false)
}

- (())formUnionWithCharacterSet:(id)other {
    combine_sets(env, this, other, true)
}

- (())formIntersectionWithCharacterSet:(id)other {
    combine_sets(env, this, other, false)
}

- (())invert {
    env.objc.borrow_mut::<CharacterSetHostObject>(this).invert()
}

@end

@implementation _touchHLE_NSCharacterSet: NSCharacterSet
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<CharacterSetHostObject>::default(), &mut env.mem)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}
@end

@implementation _touchHLE_NSMutableCharacterSet: NSMutableCharacterSet
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<CharacterSetHostObject>::default(), &mut env.mem)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    copy_set(env, this, false, false)
}
@end

};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_digits_are_distinct_from_other_numbers() {
        let digits = CharacterSetHostObject::digits();
        assert_eq!((0..=u16::MAX).filter(|&c| digits.member(c)).count(), 370);
        for c in ['0', '9', '\u{0662}', '\u{096b}', '\u{ff17}'] {
            assert!(digits.member(c as u16));
        }
        for c in ['/', ':', '\u{00b2}', '\u{00bd}', '\u{2170}'] {
            assert!(!digits.member(c as u16));
        }
    }

    #[test]
    fn inverted_unions_copies_and_ranges_are_independent() {
        let digits = CharacterSetHostObject::digits();
        let mut other = CharacterSetHostObject::from_chars("0+".chars());
        other.invert();
        let mut set = digits.clone();
        set.combine(&other, true);
        assert!(set.member(b'0' as u16));
        assert!(!set.member(b'+' as u16));
        set.combine(&digits, false);
        set.change_range(
            NSRange {
                location: 0xfffe,
                length: u32::MAX,
            },
            true,
        );
        set.change_range(
            NSRange {
                location: 0,
                length: 64,
            },
            false,
        );
        assert!(!set.member(b'0' as u16));
        assert!(set.member(0xffff));
        assert!(digits.member(b'0' as u16));
        assert!(!digits.member(0xffff));
    }
}
