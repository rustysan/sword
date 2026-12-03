x: @env('local') local @elseif(true) other @endenv
@env('local', 'stag*') starred @endenv
@env(['local', 'production']) listed @else notlisted @endenv
@production prod @else notprod @endproduction
@session('status') [{{ $value }}] @endsession
@session('count') [{{ $value }}] @endsession
@session('nothing') never @endsession
@session('missing') never @endsession
@session('status') outer {{ $value }} @session('count') inner {{ $value }} @endsession again {{ $value }} @endsession
@context('trace') [{{ $value }}] @endcontext
@context('absent') never @endcontext
