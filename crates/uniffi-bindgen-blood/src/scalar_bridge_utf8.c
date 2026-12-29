/* UniFFI trusts top-level string bytes as UTF-8. Reject overlong sequences,
 * surrogate code points, truncation and values beyond U+10FFFF before Rust. */
static int uniffi_blood_valid_utf8(const uint8_t *s, size_t n) {
    size_t i = 0;
    while (i < n) {
        uint8_t b = s[i++];
        if (b < 0x80) continue;
        size_t extra;
        uint32_t cp;
        uint32_t minimum;
        if (b >= 0xc2 && b <= 0xdf) { extra = 1; cp = b & 0x1f; minimum = 0x80; }
        else if (b >= 0xe0 && b <= 0xef) { extra = 2; cp = b & 0x0f; minimum = 0x800; }
        else if (b >= 0xf0 && b <= 0xf4) { extra = 3; cp = b & 0x07; minimum = 0x10000; }
        else return 0;
        if (extra > n - i) return 0;
        while (extra--) {
            uint8_t next = s[i++];
            if ((next & 0xc0) != 0x80) return 0;
            cp = (cp << 6) | (next & 0x3f);
        }
        if (cp < minimum || (cp >= 0xd800 && cp <= 0xdfff) || cp > 0x10ffff) return 0;
    }
    return 1;
}
