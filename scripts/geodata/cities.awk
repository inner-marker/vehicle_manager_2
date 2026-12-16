# Rewrites GeoNames' cities500.txt (tab-separated, no header, unquoted names) as a CSV for
# ogr2ogr (scripts/geodata/build.sh): name, country code, time zone, feature code, population,
# latitude, longitude, and two search names (8c, #095): `search_name` from the name and
# `search_ascii` from GeoNames' ASCII name ("Zürich" is both `zurich` and `zuerich`).
# Abandoned, destroyed, and historical places (PPLQ, PPLW, PPLH, PPLCH) are left out: they
# could otherwise be "the nearest town" (#061).
#
#   awk -F '\t' -f cities.awk cities500.txt > cities.csv

# A name's search name, as geocoder::search_key writes it: lowercase, the same accents taken
# off, and each run of anything but a-z and 0-9 one space. awk may read bytes, so each
# accented letter is matched whole; the list is FOLDS in crates/geocoder/src/lib.rs, in both
# cases (a test there checks they agree).
function key(s) {
    s = tolower(s)
    gsub(/à|À|á|Á|â|Â|ã|Ã|ä|Ä|å|Å|ā|Ā|ă|Ă|ą|Ą/, "a", s)
    gsub(/æ|Æ/, "ae", s)
    gsub(/ç|Ç|ć|Ć|ĉ|Ĉ|ċ|Ċ|č|Č/, "c", s)
    gsub(/ď|Ď|đ|Đ|ð|Ð/, "d", s)
    gsub(/è|È|é|É|ê|Ê|ë|Ë|ē|Ē|ĕ|Ĕ|ė|Ė|ę|Ę|ě|Ě/, "e", s)
    gsub(/ĝ|Ĝ|ğ|Ğ|ġ|Ġ|ģ|Ģ/, "g", s)
    gsub(/ĥ|Ĥ|ħ|Ħ/, "h", s)
    gsub(/ì|Ì|í|Í|î|Î|ï|Ï|ĩ|Ĩ|ī|Ī|ĭ|Ĭ|į|Į|ı/, "i", s)
    gsub(/ĵ|Ĵ/, "j", s)
    gsub(/ķ|Ķ/, "k", s)
    gsub(/ĺ|Ĺ|ļ|Ļ|ľ|Ľ|ŀ|Ŀ|ł|Ł/, "l", s)
    gsub(/ñ|Ñ|ń|Ń|ņ|Ņ|ň|Ň|ŉ/, "n", s)
    gsub(/ò|Ò|ó|Ó|ô|Ô|õ|Õ|ö|Ö|ø|Ø|ō|Ō|ŏ|Ŏ|ő|Ő/, "o", s)
    gsub(/œ|Œ/, "oe", s)
    gsub(/ŕ|Ŕ|ŗ|Ŗ|ř|Ř/, "r", s)
    gsub(/ś|Ś|ŝ|Ŝ|ş|Ş|š|Š|ș|Ș/, "s", s)
    gsub(/ß/, "ss", s)
    gsub(/ţ|Ţ|ť|Ť|ŧ|Ŧ|ț|Ț/, "t", s)
    gsub(/þ|Þ/, "th", s)
    gsub(/ù|Ù|ú|Ú|û|Û|ü|Ü|ũ|Ũ|ū|Ū|ŭ|Ŭ|ů|Ů|ű|Ű|ų|Ų/, "u", s)
    gsub(/ŵ|Ŵ/, "w", s)
    gsub(/ý|Ý|ÿ|Ÿ|ŷ|Ŷ/, "y", s)
    gsub(/ź|Ź|ż|Ż|ž|Ž/, "z", s)
    gsub(/’|‘|`|´/, "", s)
    gsub(/'/, "", s)
    gsub(/ʻ/, "", s)
    gsub(/[^a-z0-9]+/, " ", s)
    gsub(/^ +| +$/, "", s)
    return s
}

BEGIN {
    OFS = ","
    print "name,country_code,time_zone,feature_code,population,lat,lon,search_name,search_ascii"
}

$8 == "PPLQ" || $8 == "PPLW" || $8 == "PPLH" || $8 == "PPLCH" { next }

{
    name = $2
    gsub(/"/, "\"\"", name)
    print "\"" name "\"", $9, $18, $8, $15 + 0, $5, $6, "\"" key($2) "\"", "\"" key($3) "\""
}
