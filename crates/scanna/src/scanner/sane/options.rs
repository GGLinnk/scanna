use std::ffi::{CString, c_char};

use crate::scanner::{Control, Maintenance, ScannerError, Values};

use super::{
    api::{Descriptor, check},
    session::{Session, text},
};

const GET: i32 = 0;
const SET: i32 = 1;
const BOOL: i32 = 0;
const INT: i32 = 1;
const FIXED: i32 = 2;
const STRING: i32 = 3;
const BUTTON: i32 = 4;
const NO_CONSTRAINT: i32 = 0;
const RANGE: i32 = 1;
const WORD_LIST: i32 = 2;
const STRING_LIST: i32 = 3;
const SOFT_SELECT: i32 = 1;
const INACTIVE: i32 = 1 << 5;
const FIXED_SCALE: i32 = 1 << 16;

const DUPLEX: &str = "duplex";
const ADF_MODE_NAMES: [&str; 2] = ["adf-mode", "adf_mode"];

pub(super) const SOURCE: &str = "source";
pub(super) const MODE: &str = "mode";
pub(super) const RESOLUTION: &str = "resolution";
pub(super) const BRIGHTNESS: &str = "brightness";
pub(super) const CONTRAST: &str = "contrast";

pub(in crate::scanner) fn maintenance(
    id: &str,
    requested: Option<Maintenance>,
) -> Result<Vec<Maintenance>, ScannerError> {
    let api = super::api::Api::load()?;
    let session = Session::open(&api, id)?;
    let mut available = Vec::new();
    for action in [Maintenance::Calibrate, Maintenance::Focus] {
        let button = action.names().iter().find_map(|name| {
            let (index, option) = session.option(name)?;
            (option.kind == BUTTON && option.cap & SOFT_SELECT != 0).then_some(index)
        });
        if let Some(index) = button {
            available.push(action);
            if requested == Some(action) {
                // A SANE button has no parameter value. Re-query options after any action.
                session.control(index, SET, std::ptr::null_mut())?;
                return Ok(available);
            }
        }
    }
    if let Some(action) = requested {
        return Err(ScannerError::MaintenanceUnavailable(action.label()));
    }
    Ok(available)
}

impl Session<'_> {
    fn option(&self, name: &str) -> Option<(i32, &Descriptor)> {
        let mut count = 0i32;
        // Option zero is the integer number of current option descriptors.
        self.control(0, GET, (&mut count as *mut i32).cast()).ok()?;
        (1..count).find_map(|index| {
            let entry = unsafe { (self.api.descriptor)(self.handle, index).as_ref() }?;
            (entry.cap & INACTIVE == 0 && text(entry.name) == name).then_some((index, entry))
        })
    }

    fn control(
        &self,
        index: i32,
        action: i32,
        value: *mut std::ffi::c_void,
    ) -> Result<(), ScannerError> {
        // Each caller provides storage compatible with the selected descriptor.
        let status =
            unsafe { (self.api.control)(self.handle, index, action, value, std::ptr::null_mut()) };
        check(
            status,
            if action == GET {
                "read a scanner option"
            } else {
                "set a scanner option"
            },
        )
    }

    pub(super) fn string(&self, name: &str) -> Option<String> {
        let (index, option) = self.option(name)?;
        if option.kind != STRING || option.size <= 0 {
            return None;
        }
        let mut value = vec![0u8; option.size as usize];
        self.control(index, GET, value.as_mut_ptr().cast()).ok()?;
        let end = value.iter().position(|byte| *byte == 0)?;
        Some(String::from_utf8_lossy(&value[..end]).into_owned())
    }

    pub(super) fn strings(&self, name: &str) -> Vec<String> {
        let Some((_, option)) = self.option(name) else {
            return Vec::new();
        };
        if option.constraint_type != STRING_LIST || option.constraint.is_null() {
            return Vec::new();
        }
        // SANE's string-list constraint is terminated with a null pointer.
        let mut entry = option.constraint.cast::<*const c_char>();
        let mut values = Vec::new();
        while let Some(value) = unsafe { (*entry).as_ref() } {
            values.push(text(value));
            entry = unsafe { entry.add(1) };
        }
        values
    }

    pub(super) fn set_string(&self, name: &str, value: &str) -> Result<(), ScannerError> {
        if self.string(name).as_deref() == Some(value) {
            return Ok(());
        }
        let (index, option) = self.option(name).ok_or(ScannerError::SourceMissing)?;
        let value = CString::new(value).map_err(|_| ScannerError::SourceMissing)?;
        if option.kind != STRING
            || option.cap & SOFT_SELECT == 0
            || option.size < 0
            || value.as_bytes_with_nul().len() > option.size as usize
        {
            return Err(ScannerError::SourceMissing);
        }
        let mut bytes = vec![0u8; option.size as usize];
        bytes[..value.as_bytes_with_nul().len()].copy_from_slice(value.as_bytes_with_nul());
        self.control(index, SET, bytes.as_mut_ptr().cast())
    }

    fn duplex_switch(&self) -> Option<i32> {
        let (index, option) = self.option(DUPLEX)?;
        (option.kind == BOOL
            && option.size as usize == size_of::<i32>()
            && option.cap & SOFT_SELECT != 0
            && option.constraint_type == NO_CONSTRAINT)
            .then_some(index)
    }

    fn adf_modes(&self) -> Option<(&'static str, String, String)> {
        ADF_MODE_NAMES.into_iter().find_map(|name| {
            let (_, option) = self.option(name)?;
            if option.kind != STRING || option.cap & SOFT_SELECT == 0 || option.size <= 0 {
                return None;
            }
            let values = self.strings(name);
            let (simplex, duplex) = adf_mode_pair(&values)?;
            Some((name, simplex.to_owned(), duplex.to_owned()))
        })
    }

    pub(super) fn duplex_enabled(&self) -> Option<bool> {
        if let Some(index) = self.duplex_switch() {
            let mut word = 0i32;
            self.control(index, GET, (&mut word as *mut i32).cast())
                .ok()?;
            return Some(word != 0);
        }
        let (name, simplex, duplex) = self.adf_modes()?;
        let current = self.string(name)?;
        if current == simplex {
            Some(false)
        } else if current == duplex {
            Some(true)
        } else {
            None
        }
    }

    pub(super) fn set_duplex(&self, enabled: bool) -> Result<(), ScannerError> {
        if let Some(index) = self.duplex_switch() {
            let mut word = i32::from(enabled);
            self.control(index, SET, (&mut word as *mut i32).cast())?;
        } else if let Some((name, simplex, duplex)) = self.adf_modes() {
            let value = if enabled { duplex } else { simplex };
            self.set_string(name, &value)?;
        } else {
            return Err(ScannerError::SourceMissing);
        }
        if self.duplex_enabled() == Some(enabled) {
            Ok(())
        } else {
            Err(ScannerError::SourceMissing)
        }
    }

    pub(super) fn number(&self, name: &str) -> Option<Control> {
        let (index, option) = self.option(name)?;
        if !matches!(option.kind, INT | FIXED)
            || option.cap & SOFT_SELECT == 0
            || option.constraint.is_null()
            || option.size as usize != size_of::<i32>()
        {
            return None;
        }
        let scale = if option.kind == FIXED { FIXED_SCALE } else { 1 };
        let mut current = 0i32;
        self.control(index, GET, (&mut current as *mut i32).cast())
            .ok()?;
        let words = option.constraint.cast::<i32>();
        let values = match option.constraint_type {
            RANGE => {
                // SANE defines a range as three adjacent SANE_Word values.
                let [min, max, step] =
                    unsafe { *words.cast::<[i32; 3]>() }.map(|word| word / scale);
                if min > max {
                    return None;
                }
                Values::Range { min, max, step }
            }
            WORD_LIST => {
                // The first word is the number of following allowed values.
                let count = usize::try_from(unsafe { *words }).ok()?;
                let values = unsafe { std::slice::from_raw_parts(words.add(1), count) };
                Values::List(values.iter().map(|value| value / scale).collect())
            }
            _ => return None,
        };
        Some(Control {
            current: current / scale,
            values,
        })
    }

    pub(super) fn set_number(&self, name: &str, value: Option<i32>) -> Result<(), ScannerError> {
        let Some(value) = value else { return Ok(()) };
        let (index, option) = self.option(name).ok_or(ScannerError::SourceMissing)?;
        if !matches!(option.kind, INT | FIXED)
            || option.cap & SOFT_SELECT == 0
            || option.size as usize != size_of::<i32>()
        {
            return Err(ScannerError::SourceMissing);
        }
        let mut word = if option.kind == FIXED {
            value.saturating_mul(FIXED_SCALE)
        } else {
            value
        };
        self.control(index, SET, (&mut word as *mut i32).cast())
    }
}

fn adf_mode_pair(values: &[String]) -> Option<(&str, &str)> {
    let [first, second] = values else { return None };
    if first.eq_ignore_ascii_case("simplex") && second.eq_ignore_ascii_case("duplex") {
        Some((first, second))
    } else if second.eq_ignore_ascii_case("simplex") && first.eq_ignore_ascii_case("duplex") {
        Some((second, first))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recognized_mode_pairs_enable_a_sides_choice() {
        let recognized = ["DUPLEX", "Simplex"].map(String::from);
        assert_eq!(adf_mode_pair(&recognized), Some(("Simplex", "DUPLEX")));
        for unknown in [
            vec!["Simplex"],
            vec!["Single", "Batch"],
            vec!["Simplex", "Duplex", "Auto"],
        ] {
            let values: Vec<_> = unknown.into_iter().map(String::from).collect();
            assert_eq!(adf_mode_pair(&values), None);
        }
    }
}
