//! Which battery level belongs to which Bluetooth device.

// Tìm mức pin của thiết bị dựa trên địa chỉ Bluetooth nằm trong mã thiết bị của Windows.
// Không ghép theo tên vì hai kết nối có thể trùng tên nhưng khác mức pin.
pub fn level(addresses: &[String], levels: &[(String, u8)]) -> Option<u8> {
    let wanted: Vec<String> = addresses.iter().map(|a| a.replace(':', "").to_ascii_uppercase()).filter(|a| a.len() == 12).collect();
    let belongs = |id: &str| {
        let id = id.to_ascii_uppercase();
        wanted.iter().any(|a| id.contains(a.as_str()))
    };
    levels.iter().find(|(id, _)| belongs(id)).map(|(_, v)| (*v).min(100))
}

#[cfg(test)]
mod tests {
    use super::level;

    // Hai thiết bị trùng tên chỉ khác địa chỉ thì mỗi địa chỉ phải lấy đúng mức pin của nó.
    #[test]
    fn a_level_follows_the_address() {
        let levels = [(r"BTHLE\DEV_AABBCCDDEE01\7&1".to_string(), 50), (r"BTHLE\DEV_AABBCCDDEE02\7&1".to_string(), 100)];
        assert_eq!(level(&["aa:bb:cc:dd:ee:02".into()], &levels), Some(100));
        assert_eq!(level(&["aa:bb:cc:dd:ee:01".into()], &levels), Some(50));
        assert_eq!(level(&["aa:bb:cc:dd:ee:03".into()], &levels), None);
        assert_eq!(level(&[String::new()], &levels), None);
    }
}
