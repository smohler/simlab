#!/usr/bin/env perl
use strict;
use warnings;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $metric = $ARGV[0] || 'lcom';
my $config = read_config('quality.toml');
my $lcom_threshold = $config->{thresholds}{lcom_threshold} || 2;

while (my $line = <STDIN>) {
    chomp $line;

    # Skip ANSI escape codes and parse qlty metrics table
    $line =~ s/\e\[[0-9;]*m//g;

    # Match lines like: " src/graph/mod.rs              |       3 |    17 |     11 |    45 |      24 |    3 |   291 |   252 "
    # Columns: name | classes | funcs | fields | cyclo | complex | LCOM | lines | LOC
    if ($line =~ /^\s*([^\|]+?)\s*\|\s*\d+\s*\|\s*\d+\s*\|\s*\d+\s*\|\s*\d+\s*\|\s*\d+\s*\|\s*(\d+)\s*\|\s*\d+\s*\|\s*\d+\s*$/) {
        my ($file, $lcom) = ($1, $2);
        $file =~ s/^\s+|\s+$//g;

        # Skip TOTAL summary line
        next if $file =~ /^TOTAL/i;

        if ($lcom > $lcom_threshold) {
            my $location = "$file:1";
            my $desc = "LCOM $lcom (max: $lcom_threshold) - low cohesion";
            emit_issue('LCOM', $location, $desc);
        }
    }
}
