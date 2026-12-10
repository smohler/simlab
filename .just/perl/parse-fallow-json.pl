#!/usr/bin/env perl
use strict;
use warnings;
use JSON::PP;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $mode = $ARGV[0] || 'health';
my $config = read_config('quality.toml');
my $crap_threshold = $config->{thresholds}{crap_threshold} || 30;
my $cyclomatic_threshold = $config->{thresholds}{cyclomatic_complexity} || 30;

my $json_text = do { local $/; <STDIN> };
my $data = eval { decode_json($json_text) };

exit 0 unless $data && ref($data) eq 'HASH';

if ($mode eq 'duplication') {
    my $dupes = $data->{duplicates} || [];
    foreach my $dupe (@$dupes) {
        my $lines = $dupe->{lines} || 0;
        my $locations = $dupe->{locations} || [];
        next unless @$locations >= 2;

        my $primary = $locations->[0];
        my $file = $primary->{file} || '';
        my $line = $primary->{line} || 1;
        my $location = "$file:$line";

        my @others = map { "$_->{file}:$_->{line}" } @$locations[1..$#$locations];
        my $desc = "$lines-line clone at " . join(', ', @others);
        emit_issue('DUPLICATION', $location, $desc);
    }
} else {
    my $files = $data->{files} || [];
    foreach my $file_data (@$files) {
        my $file = $file_data->{file} || '';
        my $functions = $file_data->{functions} || [];

        foreach my $func (@$functions) {
            my $name = $func->{name} || '';
            my $line = $func->{line} || 1;
            my $crap = $func->{crap};
            my $cyclomatic = $func->{cyclomatic};

            my $location = "$file:$line";

            if (defined $crap && $crap >= $crap_threshold) {
                my $desc = sprintf("CRAP %.1f - %s", $crap, $name);
                emit_issue('CRAP-JS', $location, $desc);
            }

            if (defined $cyclomatic && $cyclomatic >= $cyclomatic_threshold) {
                my $desc = "cyclomatic $cyclomatic (max: $cyclomatic_threshold) - $name";
                emit_issue('COMPLEXITY-JS', $location, $desc);
            }
        }
    }
}
