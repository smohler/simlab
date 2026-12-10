#!/usr/bin/env perl
# The gate's verdict (#69), shared by `check::all` and `check::done`.
#
# Reads everything the _check-* recipes printed. A line starting `SKIPPED: ` is a check that
# could not run because its tool is missing; every other line is a finding. The old recipes
# skipped a missing tool silently and then printed "ALL CHECKS PASS", which on a machine
# without fallow, cargo-crap or qlty meant only clippy, tsc and the two size checks had run.
#
#   findings            -> fail (as before)
#   no findings, skips  -> name each skip and never say ALL CHECKS PASS;
#                          fail when CI is set (CI=1 / CI=true, as GitHub Actions sets it)
#   neither             -> ALL CHECKS PASS
#
# Usage: perl verdict.pl all|done < collected-output
use strict;
use warnings;
use File::Basename qw(dirname);

my $mode = shift // 'all';
my (@skips, @findings);
while (my $line = <STDIN>) {
    if ($line =~ /^SKIPPED: /) { push @skips, $line } else { push @findings, $line }
}
my $ci = defined $ENV{CI} && $ENV{CI} ne '' && $ENV{CI} ne '0' && lc $ENV{CI} ne 'false';

sub table {
    open my $fh, '|-', 'perl', dirname(__FILE__) . '/format-table.pl' or die "format-table.pl: $!";
    print $fh @findings;
    close $fh;
}

if (@findings) {
    if ($mode eq 'all') { print "\nIssues found:\n"; table(); }
    print @skips;
    print $mode eq 'all' ? "❌ " . scalar(@findings) . " issues found\n"
                         : "⚠️  NOT DONE - Continue refactoring\n";
    exit 1;
}
if (@skips) {
    print "\n", @skips;
    my $n = scalar @skips;
    if ($ci) {
        print "❌ $n check(s) SKIPPED and CI is set: install the missing tools\n";
        exit 1;
    }
    print "⚠️  The checks that ran pass, but $n were SKIPPED: this is NOT a full pass\n";
    exit 0;
}
print $mode eq 'all' ? "\n✅ ALL CHECKS PASS\n" : "✅ ALL CHECKS PASS - YOU ARE DONE!\n";
exit 0;
