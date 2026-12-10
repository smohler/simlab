#!/usr/bin/env perl
use strict;
use warnings;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $config = read_config('quality.toml');
my $target = $config->{thresholds}{file_length_target} || 250;
my $grace = $config->{thresholds}{file_length_grace} || 313;

while (my $line = <STDIN>) {
    chomp $line;
    next if $line =~ /total$/;

    if ($line =~ /^\s*(\d+)\s+(.+)$/) {
        my ($loc, $file) = ($1, $2);
        next if $loc <= $target;

        my $location = "$file:1";
        my $desc;

        if ($loc > $grace) {
            $desc = "$loc lines (exceeds grace: $grace, target: $target)";
            emit_issue('FILE-LENGTH', $location, $desc);
        }
    }
}
