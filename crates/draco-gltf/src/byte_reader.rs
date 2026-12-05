//! Small checked conversions from byte slices to fixed-width scalar storage.

pub(crate) fn array<const N: usize>(bytes: &[u8]) -> Option<[u8; N]> {
    bytes.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::array;

    #[test]
    fn accepts_exact_width() {
        assert_eq!(array::<3>(&[1, 2, 3]), Some([1, 2, 3]));
    }

    #[test]
    fn rejects_short_and_long_slices() {
        assert_eq!(array::<3>(&[1, 2]), None);
        assert_eq!(array::<3>(&[1, 2, 3, 4]), None);
    }
}
