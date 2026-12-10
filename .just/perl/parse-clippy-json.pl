#!/usr/bin/env perl
use strict;
use warnings;
use JSON::PP;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $config = read_config('quality.toml');
my $warn_start = $config->{grace_periods}{function_length_warn_start} || 17;
my $warn_end = $config->{grace_periods}{function_length_warn_end} || 20;
my $error_threshold = $config->{grace_periods}{function_length_error} || 21;
# Clippy prints "this function has too many lines (N/LIMIT)" with LIMIT from
# clippy.toml's too-many-lines-threshold, which must equal this. Matching a
# hardcoded 16 meant that if clippy failed to resolve the root clippy.toml the
# message read (25/100), the pattern never matched, and the check reported zero
# issues while exiting 0.
my $limit = $config->{thresholds}{function_length} || 16;

while (my $line = <STDIN>) {
    chomp $line;
    next unless $line =~ /^\{/;

    my $diag = eval { decode_json($line) };
    next unless $diag && ref($diag) eq 'HASH';
    next unless $diag->{reason} && $diag->{reason} eq 'compiler-message';

    my $msg = $diag->{message};
    next unless $msg && ref($msg) eq 'HASH';

    my $code = $msg->{code}{code} || '';
    my $text = $msg->{message} || '';
    my $spans = $msg->{spans};
    next unless $spans && ref($spans) eq 'ARRAY' && @$spans;

    my $span = $spans->[0];
    my $file = $span->{file_name} || '';
    my $line_num = $span->{line_start} || 0;

    if ($code eq 'clippy::too_many_lines' && $text =~ m{(\d+)/(\d+)\b}) {
        my ($actual, $used) = ($1, $2);
        # The limit clippy actually applied. If it is not ours, clippy resolved a
        # different clippy.toml (a member override, or none at all) and every
        # judgement below is against the wrong band. Reported as an issue rather
        # than `die`: this script is not the last command in _check-clippy's
        # pipeline, so its exit status is discarded and a die would print a
        # message while the check still passed -- the exact soft failure S-76 is
        # about. An emitted issue is what the aggregator counts.
        if ($used != $limit) {
            emit_issue('CLIPPY', 'clippy.toml',
                "clippy applied a $used-line limit, quality.toml says $limit: "
              . "root clippy.toml did not resolve, all function-length "
              . "judgements are against the wrong band");
            exit 1;
        }
        next if $actual < $warn_start;

        my $location = "$file:$line_num";
        my $desc = "$actual/$limit lines";

        if ($actual >= $error_threshold) {
            emit_issue('CLIPPY', $location, $desc);
        }
    } elsif ($code eq 'clippy::cognitive_complexity' && $text =~ /complexity of (\d+)/) {
        my $complexity = $1;
        my $threshold = $config->{thresholds}{cognitive_complexity} || 15;

        if ($complexity > $threshold) {
            my $location = "$file:$line_num";
            my $desc = "cognitive complexity $complexity/$threshold";
            emit_issue('CLIPPY', $location, $desc);
        }
    }
}
