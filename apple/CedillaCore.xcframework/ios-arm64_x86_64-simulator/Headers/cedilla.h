/*
 * Cedilla: on-device restoration of Turkish letters.
 * Copyright (c) 2026 devbarans. All rights reserved.
 *
 * All functions take UTF-8 input and write UTF-8 output into a buffer owned
 * by the caller. They return the number of bytes the result needs; when that
 * is larger than `capacity`, nothing is written and the call can be repeated
 * with a larger buffer. The functions are thread-safe.
 */

#ifndef CEDILLA_H
#define CEDILLA_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Letter bits for cedilla_restore. */
#define CEDILLA_LETTER_C 1u  /* ç */
#define CEDILLA_LETTER_G 2u  /* ğ */
#define CEDILLA_LETTER_I 4u  /* ı and İ */
#define CEDILLA_LETTER_O 8u  /* ö */
#define CEDILLA_LETTER_S 16u /* ş */
#define CEDILLA_LETTER_U 32u /* ü */

/* Letters Apple's Vision OCR loses (ğ, ı/İ, ş); it keeps ç, ö and ü. */
#define CEDILLA_LETTERS_OCR (CEDILLA_LETTER_G | CEDILLA_LETTER_I | CEDILLA_LETTER_S)
/* All six letters, for text typed without Turkish characters. */
#define CEDILLA_LETTERS_ALL 63u

/* Output size that is always large enough for cedilla_restore. */
size_t cedilla_restore_capacity(size_t length);

/* Restores the selected Turkish letters with the bundled model. */
size_t cedilla_restore(const uint8_t *input, size_t length, uint32_t letters,
                       uint8_t *output, size_t capacity);

/* Lower-cases and removes Turkish diacritics, for search keys. */
size_t cedilla_fold(const uint8_t *input, size_t length,
                    uint8_t *output, size_t capacity);

/* Library version, NUL-terminated, static lifetime. */
const char *cedilla_version(void);

#ifdef __cplusplus
}
#endif

#endif /* CEDILLA_H */
