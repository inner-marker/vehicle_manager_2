#!/bin/sh
# Builds the geocoder's GeoPackage (decision #059) from the three frozen source zips.
# Runs inside the pinned GDAL image (the Dockerfile's geodata stage, or fetch-geodata.sh).
#
#   build.sh <folder with the zips and sources.sha256> <output .gpkg> <data version>
#
# The layout it writes is the one crates/geocoder/src/lib.rs documents.
set -eu

src="$1"
out="$2"
version="$3"
# Boundary simplification, in degrees (about 110 m at the equator).
tolerance="${GEODATA_SIMPLIFY:-0.001}"

cd "$src"
# Refuse anything but the frozen sources.
sha256sum -c sources.sha256

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
rm -f "$out"

# Countries: Natural Earth's corrected code (ISO_A2_EH fixes France, Norway, Kosovo); the
# few areas with no code at all are left out, so points there get the nearest country. The
# three-letter code and the short form of the name ("United States") are for finding a
# country by what a spreadsheet calls it (8c, #095).
ogr2ogr -f GPKG "$out" "/vsizip/$src/ne_10m_admin_0_countries.zip/ne_10m_admin_0_countries.shp" \
    -nln countries -nlt PROMOTE_TO_MULTI -lco GEOMETRY_NAME=geom -lco FID=fid \
    -simplify "$tolerance" -dialect SQLite \
    -sql "SELECT ISO_A2_EH AS country_code, NAME AS name, ISO_A3_EH AS iso_a3, NAME_LONG AS name_long, geometry FROM ne_10m_admin_0_countries WHERE ISO_A2_EH NOT IN ('-99', '')"

# States and provinces; the few with no name take the English name, then the country's.
# Their postal codes (MA, ON) are for "City, ST" (8c).
ogr2ogr -f GPKG -update "$out" "/vsizip/$src/ne_10m_admin_1_states_provinces.zip/ne_10m_admin_1_states_provinces.shp" \
    -nln regions -nlt PROMOTE_TO_MULTI -lco GEOMETRY_NAME=geom -lco FID=fid \
    -simplify "$tolerance" -dialect SQLite \
    -sql "SELECT iso_a2 AS country_code, COALESCE(NULLIF(name, ''), NULLIF(name_en, ''), admin) AS name, NULLIF(postal, '') AS postal, geometry FROM ne_10m_admin_1_states_provinces WHERE iso_a2 NOT IN ('-99', '')"

# Cities: rewritten as a CSV with quoted names and search names (cities.awk says how).
unzip -q -o cities500.zip cities500.txt -d "$work"
awk -F '\t' -f "$(dirname "$0")/cities.awk" "$work/cities500.txt" > "$work/cities.csv"
# The columns' types, in GDAL's sidecar file (otherwise every column is text).
echo '"String","String","String","String","Integer","Real","Real","String","String"' > "$work/cities.csvt"
ogr2ogr -f GPKG -update "$out" "$work/cities.csv" \
    -nln cities -nlt POINT -a_srs EPSG:4326 -lco GEOMETRY_NAME=geom -lco FID=fid \
    -oo X_POSSIBLE_NAMES=lon -oo Y_POSSIBLE_NAMES=lat -oo KEEP_GEOM_COLUMNS=NO
# Finding a city by its name (8c).
ogrinfo -q "$out" -sql "CREATE INDEX cities_search_name ON cities (search_name)"
ogrinfo -q "$out" -sql "CREATE INDEX cities_search_ascii ON cities (search_ascii)"

# What the geocoder checks, and what About shows.
attribution='Contains GeoNames data (CC BY 4.0, geonames.org). Boundaries: Natural Earth (public domain, naturalearthdata.com).'
{
    echo 'key,value'
    echo 'format,vehicle-manager-geodata'
    echo 'format_version,2'
    echo "data_version,$version"
    echo "\"attribution\",\"$attribution\""
    echo "simplify_degrees,$tolerance"
    while read -r sum file; do echo "\"source:$file\",\"sha256:$sum\""; done < sources.sha256
} > "$work/info.csv"
ogr2ogr -f GPKG -update "$out" "$work/info.csv" -nln geodata_info -oo AUTODETECT_TYPE=NO

ogrinfo -so -q "$out"
