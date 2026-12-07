#[cfg(test)]
pub(crate) mod tests;

use crate::Error;
use std::{ffi::CString, num::NonZeroU32, str::FromStr};

#[derive(Debug, Clone)]
pub struct BindDevice {
    #[allow(unused)]
    index: NonZeroU32,
    #[allow(unused)]
    name: CString,
}

impl BindDevice {
    #[cfg(not(windows))]
    pub fn new_from_name(name: &str) -> crate::Result<Self> {
        let name = CString::new(name).map_err(|_| Error::BindDeviceInvalid)?;

        let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
        let index = NonZeroU32::new(index)
            .ok_or_else(|| Error::BindDeviceInvalidError(std::io::Error::last_os_error()))?;
        Ok(Self { index, name })
    }

    /// Windows : la carte est retrouvée par son nom (celui qu'affiche
    /// Windows, par exemple « ProtonVPN »), puis désignée par son numéro.
    #[cfg(windows)]
    pub fn new_from_name(name: &str) -> crate::Result<Self> {
        use network_interface::{NetworkInterface, NetworkInterfaceConfig};
        let cname = CString::new(name).map_err(|_| Error::BindDeviceInvalid)?;
        let cards = NetworkInterface::show().map_err(|e| {
            Error::BindDeviceInvalidError(std::io::Error::other(e.to_string()))
        })?;
        let index = cards
            .iter()
            .find(|c| c.name == name)
            .and_then(|c| NonZeroU32::new(c.index))
            .ok_or_else(|| {
                Error::BindDeviceInvalidError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("carte réseau « {name} » introuvable"),
                ))
            })?;
        Ok(Self { index, name: cname })
    }

    pub fn index(&self) -> NonZeroU32 {
        self.index
    }

    pub fn name(&self) -> &str {
        // We constructed from a string so this can't fail
        unsafe { std::str::from_utf8_unchecked(self.name.to_bytes()) }
    }

    #[cfg(target_os = "macos")]
    pub fn bind_sref(&self, sref: &socket2::Socket, is_v6: bool) -> crate::Result<()> {
        if is_v6 {
            sref.bind_device_by_index_v6(Some(self.index))
                .map_err(Error::BindDeviceSetDeviceError)
        } else {
            sref.bind_device_by_index_v4(Some(self.index))
                .map_err(Error::BindDeviceSetDeviceError)
        }
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    pub fn bind_sref(&self, sref: &socket2::Socket, _is_v6: bool) -> crate::Result<()> {
        let name = self.name.as_bytes_with_nul();
        sref.bind_device(Some(name))
            .map_err(Error::BindDeviceSetDeviceError)
    }

    /// Windows : IP_UNICAST_IF / IPV6_UNICAST_IF. Tout envoi du socket part
    /// par cette carte ; si elle disparaît, l'envoi échoue au lieu de passer
    /// par une autre carte.
    #[cfg(windows)]
    pub fn bind_sref(&self, sref: &socket2::Socket, is_v6: bool) -> crate::Result<()> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            IP_UNICAST_IF, IPPROTO_IP, IPPROTO_IPV6, IPV6_UNICAST_IF, SOCKET, setsockopt,
        };
        let raw = sref.as_raw_socket() as SOCKET;
        let set = |level: i32, name: i32, value: u32| -> std::io::Result<()> {
            let rc = unsafe {
                setsockopt(
                    raw,
                    level,
                    name,
                    (&value as *const u32).cast(),
                    std::mem::size_of::<u32>() as i32,
                )
            };
            if rc == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        };
        let index = self.index.get();
        if is_v6 {
            // L'index se donne tel quel en IPv6. Un socket double pile
            // envoie aussi en IPv4 : on le lie des deux côtés.
            set(IPPROTO_IPV6, IPV6_UNICAST_IF, index).map_err(Error::BindDeviceSetDeviceError)?;
            let _ = set(IPPROTO_IP, IP_UNICAST_IF, index.to_be());
            Ok(())
        } else {
            // En IPv4, Windows attend l'index dans l'ordre réseau.
            set(IPPROTO_IP, IP_UNICAST_IF, index.to_be()).map_err(Error::BindDeviceSetDeviceError)
        }
    }
}

impl FromStr for BindDevice {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new_from_name(s)
    }
}
