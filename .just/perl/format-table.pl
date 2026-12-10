#!/usr/bin/env perl
use strict;
use warnings;
use JSON::PP;

my @category_order = qw(CLIPPY CRAP-RUST CRAP-JS COMPLEXITY-JS LCOM FILE-LENGTH DIR-SIZE DUPLICATION TYPESCRIPT);
my %category_rank = map { $category_order[$_] => $_ } 0..$#category_order;

my @issues;
while (my $line = <STDIN>) {
    chomp $line;
    next unless $line =~ /^\{/;

    my $issue = eval { decode_json($line) };
    next unless $issue && ref($issue) eq 'HASH';
    push @issues, $issue;
}

exit 0 unless @issues;

@issues = sort {
    my $rank_a = $category_rank{$a->{category}} // 999;
    my $rank_b = $category_rank{$b->{category}} // 999;
    $rank_a <=> $rank_b || $a->{location} cmp $b->{location}
} @issues;

my $max_cat = 8;
my $max_loc = 20;
my $max_desc = 40;

foreach my $issue (@issues) {
    $max_cat = length($issue->{category}) if length($issue->{category}) > $max_cat;
    $max_loc = length($issue->{location}) if length($issue->{location}) > $max_loc;
    $max_desc = length($issue->{description}) if length($issue->{description}) > $max_desc;
}

print "\n";
printf("%-${max_cat}s | %-${max_loc}s | %s\n", 'CATEGORY', 'LOCATION', 'DESCRIPTION');
print '-' x $max_cat . '-+-' . '-' x $max_loc . '-+-' . '-' x $max_desc . "\n";

foreach my $issue (@issues) {
    printf("%-${max_cat}s | %-${max_loc}s | %s\n",
        $issue->{category},
        $issue->{location},
        $issue->{description}
    );
}

print "\n";
