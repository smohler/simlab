#!/usr/bin/env perl
use strict;
use warnings;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue);

while (my $line = <STDIN>) {
    chomp $line;

    if ($line =~ /^([^(]+)\((\d+),\d+\):\s+error\s+(TS\d+):\s+(.+)$/) {
        my ($file, $line_num, $code, $message) = ($1, $2, $3, $4);
        my $location = "$file:$line_num";
        my $desc = "$code: $message";
        emit_issue('TYPESCRIPT', $location, $desc);
    }
}
