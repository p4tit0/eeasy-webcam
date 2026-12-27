use webcam::blank_jpeg;

#[test]
fn is_a_jpeg_of_the_requested_size() {
    let jpeg = blank_jpeg(1280, 720);
    assert!(jpeg.starts_with(&[0xff, 0xd8]));
    assert!(jpeg.ends_with(&[0xff, 0xd9]));
    let frame = jpeg
        .windows(2)
        .position(|pair| pair == [0xff, 0xc0])
        .unwrap();
    assert_eq!(jpeg[frame + 5..frame + 9], [2, 208, 5, 0]);
}
