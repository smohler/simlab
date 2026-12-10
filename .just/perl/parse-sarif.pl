#!/usr/bin/env perl
use strict;
use warnings;
use JSON::PP;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue);

my $category = $ARGV[0] || 'SARIF';
my $json_text = do { local $/; <STDIN> };
my $sarif = eval { decode_json($json_text) };

exit 0 unless $sarif && ref($sarif) eq 'HASH';

my $runs = $sarif->{runs};
exit 0 unless $runs && ref($runs) eq 'ARRAY';

foreach my $run (@$runs) {
    my $results = $run->{results};
    next unless $results && ref($results) eq 'ARRAY';

    foreach my $result (@$results) {
        my $message = $result->{message}{text} || '';
        my $locations = $result->{locations};
        next unless $locations && ref($locations) eq 'ARRAY' && @$locations;

        my $loc = $locations->[0];
        my $phys_loc = $loc->{physicalLocation};
        next unless $phys_loc;

        my $artifact_loc = $phys_loc->{artifactLocation};
        my $file = $artifact_loc->{uri} || '';
        my $region = $phys_loc->{region};
        my $line = $region->{startLine} || 1;

        my $location = "$file:$line";
        emit_issue($category, $location, $message);
    }
}
