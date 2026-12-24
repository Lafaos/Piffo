use super::{Driver, Value};
use windows::{
    Win32::System::Com::*,
    core::{GUID, HSTRING, PCWSTR, VARIANT},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub struct Com {
    object: IDispatch,
    _apartment: Apartment,
}
impl Com {
    pub fn new(name: &str) -> Result<Self, String> {
        // The STA lives on the calling thread until after IDispatch is dropped.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
            let apartment = Apartment;
            let id = CLSIDFromProgID(&HSTRING::from(name))
                .map_err(|_| format!("Драйвер {name} не зарегистрирован"))?;
            let object = CoCreateInstance(&id, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER)
                .map_err(|e| format!("{name}: {e}"))?;
            Ok(Self {
                object,
                _apartment: apartment,
            })
        }
    }
    fn invoke(
        &self,
        name: &str,
        flags: DISPATCH_FLAGS,
        args: &[Value],
    ) -> windows::core::Result<VARIANT> {
        let mut id = 0;
        let key = HSTRING::from(name);
        let mut result = VARIANT::default();
        let mut put = -3;
        let mut values: Vec<VARIANT> = args
            .iter()
            .rev()
            .map(|v| match v {
                Value::Int(i) => (*i).into(),
                Value::Money(n) => (*n as f64 / 100.).into(),
                Value::Text(s) => s.as_str().into(),
            })
            .collect();
        let mut params = DISPPARAMS {
            rgvarg: values.as_mut_ptr(),
            cArgs: values.len() as u32,
            ..Default::default()
        };
        if flags == DISPATCH_PROPERTYPUT {
            params.rgdispidNamedArgs = &mut put;
            params.cNamedArgs = 1
        }
        // Automation expects arguments in reverse order. All buffers outlive Invoke.
        unsafe {
            self.object
                .GetIDsOfNames(&GUID::zeroed(), &PCWSTR(key.as_ptr()), 1, 0, &mut id)?;
            self.object.Invoke(
                id,
                &GUID::zeroed(),
                0,
                flags,
                &params,
                Some(&mut result),
                None,
                None,
            )?;
        }
        Ok(result)
    }
}
impl Driver for Com {
    fn flag(&self, key: &str) -> Result<bool, String> {
        self.invoke(
            "getParamBool",
            DISPATCH_METHOD,
            &[Value::Int(self.get(key)?)],
        )
        .and_then(|v| bool::try_from(&v))
        .map_err(|e| format!("{key}: {e}"))
    }
    fn get(&self, key: &str) -> Result<i32, String> {
        self.invoke(key, DISPATCH_PROPERTYGET, &[])
            .and_then(|v| i32::try_from(&v))
            .map_err(|e| format!("{key}: {e}"))
    }
    fn put(&self, key: &str, v: Value) -> Result<(), String> {
        self.invoke(key, DISPATCH_PROPERTYPUT, &[v])
            .map(|_| ())
            .map_err(|e| format!("{key}: {e}"))
    }
    fn call(&self, key: &str, args: &[Value]) -> Result<(), String> {
        let v = self
            .invoke(key, DISPATCH_METHOD, args)
            .map_err(|e| format!("{key}: {e}"))?;
        if matches!(
            key,
            "setParam" | "setSingleSetting" | "close" | "Disconnect"
        ) {
            return Ok(());
        }
        let code = i32::try_from(&v).map_err(|e| format!("{key}: {e}"))?;
        if code != 0 {
            return Err(format!("{key}: код {code}"));
        }
        Ok(())
    }
}
