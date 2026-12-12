use std::mem::ManuallyDrop;

use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IWiaPropertyStorage, WIA_FLAG_VALUES, WIA_LIST_COUNT, WIA_LIST_VALUES, WIA_PROP_FLAG,
            WIA_PROP_LIST, WIA_PROP_RANGE, WIA_PROP_WRITE, WIA_RANGE_MAX, WIA_RANGE_MIN,
            WIA_RANGE_STEP,
        },
        System::{
            Com::{
                CoTaskMemFree,
                StructuredStorage::{
                    InitPropVariantFromCLSID, PROPSPEC, PROPSPEC_0, PROPVARIANT, PROPVARIANT_0,
                    PROPVARIANT_0_0, PROPVARIANT_0_0_0, PRSPEC_PROPID, PropVariantClear,
                    PropVariantToBSTR, PropVariantToInt32, PropVariantToInt32VectorAlloc,
                },
            },
            Variant::VT_I4,
        },
    },
    core::{BSTR, GUID, Result},
};

use crate::scanner::{Control, Values};

#[derive(Default)]
struct Property(PROPVARIANT);

impl Drop for Property {
    fn drop(&mut self) {
        // The property owns any COM allocation indicated by its variant type.
        let _ = unsafe { PropVariantClear(&mut self.0) };
    }
}

fn spec(id: u32) -> PROPSPEC {
    PROPSPEC {
        ulKind: PRSPEC_PROPID,
        Anonymous: PROPSPEC_0 { propid: id },
    }
}

fn read(storage: &IWiaPropertyStorage, id: u32) -> Result<Property> {
    let mut property = Property::default();
    // Both arguments refer to one initialized property.
    unsafe { storage.ReadMultiple(1, &spec(id), &mut property.0) }?;
    Ok(property)
}

pub(super) fn string(storage: &IWiaPropertyStorage, id: u32) -> Result<BSTR> {
    // PropVariantToBSTR copies the value before the original property is released.
    unsafe { PropVariantToBSTR(&read(storage, id)?.0) }
}

pub(super) fn integer(storage: &IWiaPropertyStorage, id: u32) -> Result<i32> {
    // The PROPVARIANT stays alive throughout the conversion.
    unsafe { PropVariantToInt32(&read(storage, id)?.0) }
}

pub(super) fn write_int(storage: &IWiaPropertyStorage, id: u32, value: i32) -> Result<()> {
    let property = PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_I4,
                Anonymous: PROPVARIANT_0_0_0 { lVal: value },
                ..Default::default()
            }),
        },
    };
    // Numeric variants contain no allocated memory.
    unsafe { storage.WriteMultiple(1, &spec(id), &property, 0) }
}

pub(super) fn write_guid(storage: &IWiaPropertyStorage, id: u32, value: &GUID) -> Result<()> {
    // The GUID is initialized and the property wrapper owns the allocated variant.
    let property = Property(unsafe { InitPropVariantFromCLSID(value) }?);
    unsafe { storage.WriteMultiple(1, &spec(id), &property.0, 0) }
}

fn attributes(storage: &IWiaPropertyStorage, id: u32) -> Result<(u32, Property)> {
    let mut flags = 0;
    let mut descriptor = Property::default();
    // WIA returns one descriptor and one flag value for the requested property.
    unsafe { storage.GetPropertyAttributes(1, &spec(id), &mut flags, &mut descriptor.0) }?;
    Ok((flags, descriptor))
}

pub(super) fn writable_flags(storage: &IWiaPropertyStorage, id: u32) -> Result<Option<u32>> {
    let (flags, descriptor) = attributes(storage, id)?;
    let required = WIA_PROP_WRITE | WIA_PROP_FLAG;
    if flags & required != required {
        return Ok(None);
    }
    Ok(vector(&descriptor)?
        .get(WIA_FLAG_VALUES as usize)
        .map(|&mask| mask as u32))
}

pub(super) fn control(storage: &IWiaPropertyStorage, id: u32) -> Option<Control> {
    let current = integer(storage, id).ok()?;
    let (flags, descriptor) = attributes(storage, id).ok()?;
    if flags & WIA_PROP_WRITE == 0 {
        return None;
    }
    let raw = vector(&descriptor).ok()?;
    let values = if flags & WIA_PROP_LIST != 0 {
        let count = usize::try_from(*raw.get(WIA_LIST_COUNT as usize)?).ok()?;
        let start = WIA_LIST_VALUES as usize;
        let mut values = raw.get(start..start.checked_add(count)?)?.to_vec();
        values.sort_unstable();
        values.dedup();
        if values.is_empty() {
            return None;
        }
        Values::List(values)
    } else if flags & WIA_PROP_RANGE != 0 {
        let min = *raw.get(WIA_RANGE_MIN as usize)?;
        let max = *raw.get(WIA_RANGE_MAX as usize)?;
        let step = *raw.get(WIA_RANGE_STEP as usize)?;
        if min > max {
            return None;
        }
        Values::Range { min, max, step }
    } else {
        return None;
    };
    Some(Control { current, values })
}

fn vector(property: &Property) -> Result<Vec<i32>> {
    let mut values = std::ptr::null_mut();
    let mut count = 0;
    // The conversion copies the values into an array allocated by COM.
    unsafe { PropVariantToInt32VectorAlloc(&property.0, &mut values, &mut count) }?;
    let result = if values.is_null() || count == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(values, count as usize) }.to_vec()
    };
    unsafe { CoTaskMemFree(Some(values.cast())) };
    Ok(result)
}
