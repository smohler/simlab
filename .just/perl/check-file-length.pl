#!/usr/bin/env perl
# File length against quality.toml's bands, measured in RAW LINES.
#
# Replaces parse-qlty-loc.pl (S-78), which was soft in two ways at once. It read
# qlty's code-LOC column, so a 338-line file reported 294 and the 250 target was
# really a 274-ish one; and it called emit_issue only above the 313 grace, so the
# 251-313 band emitted nothing at all. Together those made the target a de-facto
# grace. `wc -l` is what CLAUDE.md's limit actually means and what a human sees.
#
# Only the error band (314+) is emitted: emit_issue has no severity, so anything
# printed here fails `just check`, and there are ~26 files legitimately sitting in
# the warn band. The warn count goes to a separate opt-in listing, never into
# check's counted stream.
use strict;
use warnings;
use File::Basename qw(dirname);
use lib dirname(__FILE__) . '/lib';
use QualityReport qw(emit_issue read_config);

my $config = read_config('quality.toml');
my $target = $config->{thresholds}{file_length_target} || 250;
my $grace  = $config->{thresholds}{file_length_grace}  || 313;

# Tracked sources only: web/node_modules and web/dist are untracked build output
# (da7fbb9), but the excludes stay explicit so a stray commit of either is caught.
my @files = grep { !m{^web/(node_modules|dist)/} }
            split /\n/, `git ls-files -- '*.rs' '*.ts'`;

for my $file (@files) {
    open my $fh, '<', $file or next;
    my $lines = 0;
    $lines++ while <$fh>;
    close $fh;
    next if $lines <= $grace;
    emit_issue('FILE-LENGTH', "$file:1",
        "$lines raw lines (exceeds grace: $grace, target: $target)");
}
