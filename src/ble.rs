//! Listens for Bluetooth signals of Apple devices.

use std::sync::Arc;
use std::time::Duration;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;
use windows::core::Result;

const APPLE: u16 = 0x004C;
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// Gets the signal strength in dBm and the data after the company number.
pub type OnData = Arc<dyn Fn(i16, &[u8]) + Send + Sync>;

pub struct Listener(BluetoothLEAdvertisementWatcher);

impl Listener {
    /// Fails when Bluetooth is switched off.
    pub fn start(on_data: OnData) -> Result<Self> {
        let watcher = BluetoothLEAdvertisementWatcher::new()?;
        watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
        watcher.Received(&TypedEventHandler::<
            BluetoothLEAdvertisementWatcher,
            BluetoothLEAdvertisementReceivedEventArgs,
        >::new(move |_, signal| match signal.as_ref() {
            Some(signal) => receive(signal, &*on_data),
            None => Ok(()),
        }))?;
        watcher.Start()?;
        Ok(Self(watcher))
    }

    pub fn is_running(&self) -> bool {
        self.0.Status().is_ok_and(|status| {
            status != BluetoothLEAdvertisementWatcherStatus::Aborted
                && status != BluetoothLEAdvertisementWatcherStatus::Stopped
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

/// Windows ends a listener when Bluetooth is switched off and does not bring it back, so this does.
pub fn keep_listening(on_data: OnData) -> ! {
    let mut listener = None;
    loop {
        if !listener.as_ref().is_some_and(Listener::is_running) {
            listener = Listener::start(on_data.clone()).ok();
        }
        std::thread::sleep(CHECK_EVERY);
    }
}

fn receive(signal: &BluetoothLEAdvertisementReceivedEventArgs, on_data: &dyn Fn(i16, &[u8])) -> Result<()> {
    let sections = signal.Advertisement()?.ManufacturerData()?;
    for index in 0..sections.Size()? {
        let section = sections.GetAt(index)?;
        if section.CompanyId()? == APPLE {
            let content = section.Data()?;
            let mut data = vec![0; content.Length()? as usize];
            DataReader::FromBuffer(&content)?.ReadBytes(&mut data)?;
            on_data(signal.RawSignalStrengthInDBm()?, &data);
        }
    }
    Ok(())
}
