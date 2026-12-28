#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The lists of samples/reference-bench.kerf as the programs that read them
# see them (docs/adr/0016-files-for-other-programs.md, "CSV" and "PDF"). Run
# by hand at the end of a milestone, like `just spike-step`; not a flake
# check.
#
# CSV: both lists in fractional inches, decimal inches and millimetres, with
# the blade allowed for, and once more in fractional inches from a copy of
# the project whose names start with = + - and @. Each file is opened in
# Gnumeric without a window (ssconvert), saved in Gnumeric's own format, and
# every cell's type and value read back from that file. It fails if a cell
# became a formula or a date, if a cell Kerf wrote as a number did not come
# back as that number, if a cell in a length column in millimetres or
# decimal inches is not a number (a sheet's size, "48 x 96", is text by
# design), if any other cell did not come back as the exact text Kerf wrote,
# or if a cell that would be read as a formula was written without its
# apostrophe.
#
# PDF: the three lists in fractional inches (Letter) and in millimetres
# (A4), each written twice and compared byte for byte, drawn to PNG pictures
# with pdftoppm and read back with pdftotext -layout. Every line of the cut
# list and the shopping list as kerf-cli prints them must be in the text:
# each size and each one-word cell as it is, and every word of the others,
# which the page may break over lines. The pictures are left in
# kerf-research/m3-evidence/check-lists/ to be looked at.
#
# Gnumeric and poppler come from nixpkgs through `nix shell`. The files they
# write are kept in their own folder.
#
#   exit 0  every check passes
#   exit 1  a check fails or a tool is missing

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
project="$root/samples/reference-bench.kerf"
evidence="$root/kerf-research/m3-evidence/check-lists"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/kerf" "$work/gnumeric"
rm -rf "$evidence"
mkdir -p "$evidence"

cd "$root"
nix develop -c cargo build --release --locked -q -p kerf-cli
target="$(nix develop -c bash -c 'echo "${CARGO_TARGET_DIR:-target}"')"
case "$target" in /*) ;; *) target="$root/$target" ;; esac
cli="$target/release/kerf-cli"

# A copy of the project whose names a spreadsheet would run as formulas:
# the legs, the top and its layer, the shelf and the vise jaw.
sed -e 's/^name = "Leg"$/name = "=1+1"/' \
  -e 's/^name = "Top"$/name = "+Top"/' \
  -e 's/^name = "Shelf"$/name = "-Shelf"/' \
  -e 's/^name = "Vise jaw"$/name = "@Vise jaw"/' \
  "$project" > "$work/kerf/guarded.kerf"
grep -q '^name = "=1+1"$' "$work/kerf/guarded.kerf"

files=()
for units in fractional-inches decimal-inches millimetres; do
  for list in cut-list shopping-list; do
    blade=()
    if [ "$list" = shopping-list ]; then blade=(--allow-blade on); fi
    "$cli" "$list" "$project" --units "$units" "${blade[@]}" --csv "$work/kerf/$list-$units.csv" > /dev/null
    files+=("$list-$units")
  done
done
for list in cut-list shopping-list; do
  "$cli" "$list" "$work/kerf/guarded.kerf" --csv "$work/kerf/$list-guarded.csv" > /dev/null
  files+=("$list-guarded")
done

# Reads Kerf's CSV and Gnumeric's saving of it, and says what is wrong,
# one line each; nothing if all is well.
cat > "$work/compare.pl" << 'EOF'
use strict;
use warnings;

my ($csv_file, $gnumeric_xml) = @ARGV;

# Kerf's CSV, by RFC 4180: rows of cells, the byte order mark dropped.
open my $in, '<:raw', $csv_file or die "cannot read $csv_file";
my $text = do { local $/; <$in> };
close $in;
utf8::decode($text) or die "$csv_file is not UTF-8";
$text =~ s/^\x{feff}// or print "no byte order mark\n";
my @rows;
my @row;
my $cell = '';
my $quoted = 0;
my $i = 0;
while ($i < length $text) {
    my $c = substr($text, $i, 1);
    if ($quoted) {
        if ($c eq '"') {
            if (substr($text, $i + 1, 1) eq '"') { $cell .= '"'; $i++; }
            else { $quoted = 0; }
        } else { $cell .= $c; }
    } elsif ($c eq '"') { $quoted = 1; }
    elsif ($c eq ',') { push @row, $cell; $cell = ''; }
    elsif ($c eq "\r" && substr($text, $i + 1, 1) eq "\n") {
        push @row, $cell; push @rows, [@row]; @row = (); $cell = ''; $i++;
    } elsif ($c eq "\n") { print "a line ends without a carriage return\n"; }
    else { $cell .= $c; }
    $i++;
}
print "the file does not end with CRLF\n" if @row || $cell ne '';

# Gnumeric's cells: row, column, value type, value. A cell with no value
# type holds an expression.
open my $xml, '<:raw', $gnumeric_xml or die "cannot read $gnumeric_xml";
my $saved = do { local $/; <$xml> };
close $xml;
utf8::decode($saved);
my %found;
while ($saved =~ m{<gnm:Cell\s+([^>]*?)(/>|>(.*?)</gnm:Cell>)}sg) {
    my ($attributes, $value) = ($1, defined $3 ? $3 : '');
    my %a = $attributes =~ /(\w+)="([^"]*)"/g;
    for ($value) {
        s/&quot;/"/g; s/&apos;/'/g; s/&lt;/</g; s/&gt;/>/g;
        s/&#(\d+);/chr($1)/ge; s/&#x([0-9a-fA-F]+);/chr(hex $1)/ge; s/&amp;/&/g;
    }
    $found{"$a{Row},$a{Col}"} = [$a{ValueType}, $value, $attributes];
}
# The formats Gnumeric gave regions of cells. General shows a number as it
# is. A fixed number of places (0.0) is what Gnumeric guesses for a column
# whose numbers all have that many, and it shows each of them as written;
# it is checked below that each does. Anything else, a date first of all,
# is a fault.
my @places;
while ($saved =~ m{<gnm:StyleRegion\s+startCol="(\d+)"\s+startRow="(\d+)"\s+endCol="(\d+)"\s+endRow="(\d+)">\s*<gnm:Style\s[^>]*?Format="([^"]*)"}sg) {
    my ($c0, $r0, $c1, $r1, $format) = ($1, $2, $3, $4, $5);
    next if $format eq 'General';
    if ($format =~ /^0(?:\.(0+))?$/) {
        push @places, [$c0, $r0, $c1, $r1, length($1 // ''), $format];
    } else {
        print "cells $r0..$r1 of columns $c0..$c1 have the format \"$format\"\n";
    }
}

my @head = @{ $rows[0] };
for my $r (0 .. $#rows) {
    for my $c (0 .. $#{ $rows[$r] }) {
        my $wrote = $rows[$r][$c];
        my $where = "row " . ($r + 1) . ", column \"$head[$c]\" (\"$wrote\")";
        # The guard: a cell that a spreadsheet runs as a formula must start
        # with an apostrophe.
        my $bare = $wrote =~ /^'([=+\-\@\t\r].*)$/s ? $1 : $wrote;
        print "$where: a formula's first character with no apostrophe\n"
            if $wrote =~ /^[=+\-\@\t\r]/ && $wrote !~ /^-?\d+(\.\d+)?$/;
        my $cell = $found{"$r,$c"};
        if ($wrote eq '') {
            print "$where: empty, and came back as \"$cell->[1]\"\n" if $cell && $cell->[1] ne '';
            next;
        }
        if (!$cell) { print "$where: missing\n"; next; }
        my ($type, $value, $attributes) = @$cell;
        if (!defined $type) { print "$where: came back as an expression ($attributes)\n"; next; }
        my $number = $wrote =~ /^-?\d+(\.\d+)?$/;
        if ($number) {
            my $written_places = $wrote =~ /\.(\d+)$/ ? length $1 : 0;
            for my $region (@places) {
                my ($c0, $r0, $c1, $r1, $shown, $format) = @$region;
                if ($c >= $c0 && $c <= $c1 && $r >= $r0 && $r <= $r1 && $written_places > $shown) {
                    print "$where: shown with the format \"$format\", which rounds it\n";
                }
            }
        }
        my $length_column = $head[$c] =~ /\((mm|in)\)$/;
        if ($r > 0 && $length_column && !$number && $wrote !~ / x /) {
            print "$where: a length in a column of numbers that is not a number\n";
        }
        if ($number) {
            if ($type ne '40' || $value + 0 != $wrote + 0) {
                print "$where: written as a number, came back as type $type \"$value\"\n";
            }
        } elsif ($type ne '60' || ($value ne $wrote && $value ne $bare)) {
            # A spreadsheet may keep the apostrophe or take it as the mark
            # of text and drop it; either way the cell is the text.
            print "$where: written as text, came back as type $type \"$value\"\n";
        }
    }
}
EOF

failed=0
for name in "${files[@]}"; do
  cp "$work/kerf/$name.csv" "$work/gnumeric/$name.csv"
  (cd "$work/gnumeric" && nix shell nixpkgs#gnumeric -c ssconvert "$name.csv" "$name.gnumeric" > /dev/null 2>&1)
  gzip -dc "$work/gnumeric/$name.gnumeric" > "$work/gnumeric/$name.xml"
  problems="$(perl "$work/compare.pl" "$work/kerf/$name.csv" "$work/gnumeric/$name.xml")"
  cells="$(grep -c '<gnm:Cell ' "$work/gnumeric/$name.xml" || true)"
  if [ -n "$problems" ]; then
    echo "check-lists: FAIL $name.csv in Gnumeric:" >&2
    echo "$problems" >&2
    failed=1
  else
    echo "check-lists: pass $name.csv: $cells cells read back from Gnumeric as written"
  fi
done
cp "$work/kerf/"*.csv "$evidence/"

for units in fractional-inches millimetres; do
  pdf="$evidence/lists-$units.pdf"
  "$cli" export "$project" "$pdf" --units "$units" > /dev/null
  "$cli" export "$project" "$work/again-$units.pdf" --units "$units" > /dev/null
  if ! cmp -s "$pdf" "$work/again-$units.pdf"; then
    echo "check-lists: FAIL lists-$units.pdf: two exports of one project differ" >&2
    failed=1
  fi
  nix shell nixpkgs#poppler-utils -c pdftoppm -r 100 -png "$pdf" "$evidence/lists-$units"
  nix shell nixpkgs#poppler-utils -c pdftotext -layout "$pdf" "$evidence/lists-$units.txt"
  for list in cut-list shopping-list; do
    "$cli" "$list" "$project" --units "$units" > "$work/$list-$units.txt"
  done
  problems="$(perl -CSDA -e '
    use strict; use warnings;
    my ($pdf_text, @lists) = @ARGV;
    open my $in, "<:encoding(UTF-8)", $pdf_text or die;
    my @pdf_lines = <$in>; close $in;
    my %token = map { $_ => 1 } map { split " " } @pdf_lines;
    my $flat = join "\n", map { join " ", split " " } @pdf_lines;
    for my $list (@lists) {
      open my $l, "<:encoding(UTF-8)", $list or die; my @lines = <$l>; close $l;
      for my $line (@lines) {
        chomp $line; next if $line =~ /^\s*$/;
        for my $cell (split /\s{2,}/, $line) {
          $cell =~ s/^\s+|\s+$//g; next if $cell eq "";
          my $whole = $cell =~ /"$/ || $cell !~ / /;
          if ($whole) {
            print "not in the PDF: \"$cell\" (from \"$line\")\n" if index($flat, $cell) < 0;
          } else {
            for my $word (split " ", $cell) {
              print "not in the PDF: the word \"$word\" of \"$cell\"\n" unless $token{$word};
            }
          }
        }
      }
    }' "$evidence/lists-$units.txt" "$work/cut-list-$units.txt" "$work/shopping-list-$units.txt")"
  pages="$(ls "$evidence"/lists-"$units"-*.png | grep -c . || true)"
  if [ -n "$problems" ]; then
    echo "check-lists: FAIL lists-$units.pdf:" >&2
    echo "$problems" >&2
    failed=1
  else
    echo "check-lists: pass lists-$units.pdf: the same bytes twice, $pages pages drawn, every line of both lists in its text"
  fi
done

# A PDF of one layer says so at the head of every page. pdftotext ends
# each page with a form feed, so each page after the first starts with one.
pdf="$evidence/lists-layer-top.pdf"
"$cli" export "$project" "$pdf" --layer Top > /dev/null
nix shell nixpkgs#poppler-utils -c pdftotext -layout "$pdf" "$evidence/lists-layer-top.txt"
pages="$(grep -c $'\f' "$evidence/lists-layer-top.txt" || true)"
titled="$(grep -cE $'^\f?reference-bench, layer Top only ' "$evidence/lists-layer-top.txt" || true)"
if [ "$pages" -lt 1 ] || [ "$titled" -ne "$pages" ]; then
  echo "check-lists: FAIL lists-layer-top.pdf: $titled of $pages pages are headed with the layer" >&2
  failed=1
else
  echo "check-lists: pass lists-layer-top.pdf: all $pages pages headed \"reference-bench, layer Top only\""
fi
echo "check-lists: the pictures are in $evidence"

if [ "$failed" -ne 0 ]; then
  echo "check-lists: FAILED" >&2
  exit 1
fi
echo "check-lists: every check passes"
