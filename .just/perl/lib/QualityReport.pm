package QualityReport;
use strict;
use warnings;
use JSON::PP;
use Exporter 'import';

our @EXPORT_OK = qw(emit_issue read_config);

sub emit_issue {
    my ($category, $location, $description) = @_;
    my $issue = {
        category => $category,
        location => $location,
        description => $description
    };
    print encode_json($issue) . "\n";
}

sub read_config {
    my ($path) = @_;
    my %config;

    open my $fh, '<', $path or return \%config;
    my $section = '';

    while (my $line = <$fh>) {
        chomp $line;
        $line =~ s/#.*$//;
        $line =~ s/^\s+|\s+$//g;
        next if $line eq '';

        if ($line =~ /^\[(\w+)\]$/) {
            $section = $1;
            $config{$section} = {};
        } elsif ($line =~ /^(\w+)\s*=\s*(.+)$/ && $section) {
            my ($key, $value) = ($1, $2);
            $value =~ s/\s*#.*$//;
            $value =~ s/^\s+|\s+$//g;
            $value =~ s/^"(.*)"$/$1/;
            $config{$section}{$key} = $value;
        }
    }
    close $fh;
    return \%config;
}

1;
