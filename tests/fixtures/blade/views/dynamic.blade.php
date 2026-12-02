<x-dynamic-component :component="$kind" tone="warn" class="big" id="b1">Body <{{ $who }}></x-dynamic-component>
<x-dynamic-component component="badge" :tone="$tone" />
<x-dynamic-component :component="$nested" :label="$who" />
@foreach($kinds as $each)<x-dynamic-component :component="$each" :label="$who" tone="fixed" />@endforeach
