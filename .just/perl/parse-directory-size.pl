#!/usr/bin/env perl
use strict;
use warnings;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $config = read_config('quality.toml');
my $max_files = $config->{thresholds}{max_files_per_directory} || 16;

my %dir_counts;
my %dir_files;

while (my $line = <STDIN>) {
    chomp $line;
    next unless $line;

    # Get directory of the file
    my $dir = dirname($line);
    $dir_counts{$dir}++;
    push @{$dir_files{$dir}}, $line;
}

# Check each directory
foreach my $dir (sort keys %dir_counts) {
    my $count = $dir_counts{$dir};

    if ($count > $max_files) {
        my $location = "$dir/";
        my $desc = "$count source files (max: $max_files) - needs module subdirectories";
        emit_issue('DIR-SIZE', $location, $desc);
    }
}
