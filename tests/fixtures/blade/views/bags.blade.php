<form>@error('email')<b>{{ $message }}</b>@enderror</form><form>@error('email', 'login')<b>{{ $message }}</b>@enderror</form>@error('email', 'missing')<em>bad</em>@enderror
