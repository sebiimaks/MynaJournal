# Encryption compatibility fixture

`age-0.12.1.json` was generated from MynaJournal commit `e2641a8`, before the
crypto/date-library migration, using `age` 0.12.1 and Chrono 0.4.45. It contains
only synthetic notes and a deliberately published test password.

The saved corpus contains a passphrase-wrapped journal key, six individually
protected notes, and six whole-journal records with the original keyed metadata
authentication. Date cases cover zero, three, six, and nine fractional digits,
a leap second, and an expanded year. The tests decrypt these fixed bytes instead
of regenerating them with the new libraries, then exercise resealing and journal
password rotation. Regenerating the file would remove the old-format baseline.

The original generator used the existing `protection::protect`, `wrap_key`, and
`encrypt_record` functions, with the production scrypt work factor of 18. Age
generated random keys and salts once; the committed output is the fixed fixture.
