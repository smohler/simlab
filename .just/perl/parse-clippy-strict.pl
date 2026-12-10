#!/usr/bin/env perl
# Emit a CLIPPY issue for ANY clippy/rustc warning in the JSON stream.
# Complements parse-clippy-json.pl (which only handles the graduated
# function-length / cognitive-complexity thresholds): this makes `just check`
# a true clippy gate rather than a complexity-only checker.
use strict;
use warnings;
use JSON::PP;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue);

my $label = $ARGV[0] || 'native';

while (my $line = <STDIN>) {
    chomp $line;
    next unless $line =~ /^\{/;

    my $diag = eval { decode_json($line) };
    next unless $diag && ref($diag) eq 'HASH';
    next unless $diag->{reason} && $diag->{reason} eq 'compiler-message';

    my $msg = $diag->{message};
    next unless $msg && ref($msg) eq 'HASH';
    next unless ($msg->{level} || '') eq 'warning';

    # Skip the aggregate "N warnings emitted" summary lines (no code, no span).
    my $spans = $msg->{spans};
    next unless $spans && ref($spans) eq 'ARRAY' && @$spans;

    my $span = $spans->[0];
    my $file = $span->{file_name} || '';
    my $line_num = $span->{line_start} || 0;
    my $code = $msg->{code}{code} || 'warning';
    emit_issue('CLIPPY', "$file:$line_num", "[$label] $code");
}
